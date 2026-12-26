//! Native printing. Windows draws the pages of the exported PDF, and they reach the printer as
//! vectors: what is printed is exactly what is exported.
#![allow(non_upper_case_globals)] // Names of the Windows API, used in patterns.
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;
use windows::Data::Pdf::PdfDocument;
use windows::Storage::Streams::IRandomAccessStream;
use windows::Win32::Foundation::{
    E_ABORT, E_FAIL, E_NOTIMPL, GlobalFree, HGLOBAL, HMODULE, RPC_E_TIMEOUT,
};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::{CLSID_WICImagingFactory, IWICImagingFactory};
use windows::Win32::Graphics::Printing::PrintTicket::*;
use windows::Win32::Storage::Xps::Printing::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::WinRT::Pdf::{
    IPdfRendererNative, PDF_RENDER_PARAMS, PdfCreateRenderer,
};
use windows::Win32::System::WinRT::{BSOS_DEFAULT, CreateRandomAccessStreamOverStream};
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{GUID, HRESULT, HSTRING, Interface, PCWSTR, Result, implement};
use windows_numerics::Matrix3x2;

/// Windows turns the few things that cannot stay vectors, such as emoji with gradients, into
/// bitmaps of 96 dpi. Pages are drawn this much larger and reduced, which gives 384 dpi.
const SCALE: f32 = 4.;

/// What the person chose in the Windows print dialog.
pub struct Job {
    printer: HSTRING,
    /// A `DEVMODEW` with the private data of the driver after it.
    settings: Vec<u8>,
    /// First and last page of each range; empty means every page.
    ranges: Vec<(u32, u32)>,
    /// Paper size in points, already turned when the orientation is landscape.
    pub paper: (f64, f64),
}

fn copy(memory: HGLOBAL) -> Vec<u8> {
    unsafe {
        let start = GlobalLock(memory).cast::<u8>();
        if start.is_null() {
            return Vec::new();
        }
        let bytes = std::slice::from_raw_parts(start, GlobalSize(memory)).to_vec();
        let _ = GlobalUnlock(memory);
        bytes
    }
}

/// Shows the Windows print dialog. `None` when it was cancelled. Call it on the interface thread,
/// outside any GPUI update: the dialog has its own message loop.
pub fn choose() -> Result<Option<Job>> {
    let mut ranges = [PRINTPAGERANGE::default(); 16];
    let mut dialog = PRINTDLGEXW {
        lStructSize: size_of::<PRINTDLGEXW>() as u32,
        hwndOwner: unsafe { GetActiveWindow() },
        Flags: PD_ALLPAGES
            | PD_USEDEVMODECOPIESANDCOLLATE
            | PD_NOSELECTION
            | PD_NOCURRENTPAGE
            | PD_HIDEPRINTTOFILE,
        nMaxPageRanges: ranges.len() as u32,
        lpPageRanges: ranges.as_mut_ptr(),
        nMinPage: 1,
        nMaxPage: 9999,
        nCopies: 1,
        nStartPage: START_PAGE_GENERAL,
        ..Default::default()
    };
    unsafe { PrintDlgExW(&mut dialog)? };
    let names = copy(dialog.hDevNames);
    let settings = copy(dialog.hDevMode);
    unsafe {
        let _ = GlobalFree(Some(dialog.hDevNames));
        let _ = GlobalFree(Some(dialog.hDevMode));
    }
    if dialog.dwResultAction != PD_RESULT_PRINT {
        return Ok(None);
    }
    // DEVNAMES: four u16, the second being where the device name starts, counted in characters.
    let names: Vec<u16> = names
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes(*b))
        .collect();
    let printer = names
        .get(1)
        .and_then(|start| names.get(usize::from(*start)..));
    let printer = printer
        .unwrap_or_default()
        .split(|c| *c == 0)
        .next()
        .unwrap_or_default();
    let chosen = &ranges[..(dialog.nPageRanges as usize).min(ranges.len())];
    let some = dialog.Flags.contains(PD_PAGENUMS);
    let ranges = chosen
        .iter()
        .filter(|_| some)
        .map(|r| (r.nFromPage, r.nToPage))
        .collect();
    Job::new(HSTRING::from_wide(printer), settings, ranges).map(Some)
}

impl Job {
    fn new(printer: HSTRING, settings: Vec<u8>, ranges: Vec<(u32, u32)>) -> Result<Self> {
        let mode = (settings.len() >= size_of::<DEVMODEW>()).then(|| settings.as_ptr().cast());
        let paper = unsafe {
            let device = CreateICW(PCWSTR::null(), &printer, PCWSTR::null(), mode);
            if device.is_invalid() {
                return Err(windows::core::Error::from_thread());
            }
            let points = |size, density| {
                let size = f64::from(GetDeviceCaps(Some(device), size));
                size * 72. / f64::from(GetDeviceCaps(Some(device), density).max(1))
            };
            let paper = (
                points(PHYSICALWIDTH, LOGPIXELSX),
                points(PHYSICALHEIGHT, LOGPIXELSY),
            );
            let _ = DeleteDC(device);
            paper
        };
        Ok(Self {
            printer,
            settings,
            ranges,
            paper,
        })
    }

    /// The printer that Windows itself provides to write a PDF; the only one that tests may use.
    pub fn to_pdf() -> Result<Self> {
        Self::new("Microsoft Print to PDF".into(), Vec::new(), Vec::new())
    }

    fn ticket(&self) -> Result<Option<IStream>> {
        if self.settings.is_empty() {
            return Ok(None);
        }
        unsafe {
            let stream = SHCreateMemStream(None).ok_or(E_FAIL)?;
            let provider = PTOpenProvider(&self.printer, 1)?;
            let size = self.settings.len() as u32;
            let mode = self.settings.as_ptr().cast();
            let done = PTConvertDevModeToPrintTicket(provider, size, mode, kPTJobScope, &stream);
            let _ = PTCloseProvider(provider);
            done?;
            stream.Seek(0, STREAM_SEEK_SET, None)?;
            Ok(Some(stream))
        }
    }

    fn wants(&self, page: u32) -> bool {
        self.ranges.is_empty()
            || self
                .ranges
                .iter()
                .any(|(from, to)| (*from..=*to).contains(&page))
    }

    /// Prints on a thread of its own and returns once the print system took every page.
    /// With `output`, what the printer produces goes to that stream instead.
    pub fn send(&self, name: &str, pdf: &[u8], output: Option<&IStream>) -> Result<()> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let result = self.pages(name, pdf, output);
            CoUninitialize();
            result
        }
    }

    unsafe fn pages(&self, name: &str, pdf: &[u8], output: Option<&IStream>) -> Result<()> {
        unsafe {
            let stream = SHCreateMemStream(Some(pdf)).ok_or(E_FAIL)?;
            let stream: IRandomAccessStream =
                CreateRandomAccessStreamOverStream(&stream, BSOS_DEFAULT)?;
            let document = PdfDocument::LoadFromStreamAsync(&stream)?.join()?;

            let device: IDXGIDevice = device()?.cast()?;
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None)?;
            let drawing = factory.CreateDevice(&device)?;
            let context = drawing.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let renderer: IPdfRendererNative = PdfCreateRenderer(&device)?;

            let targets: IPrintDocumentPackageTargetFactory = CoCreateInstance(
                &PrintDocumentPackageTargetFactory,
                None,
                CLSCTX_INPROC_SERVER,
            )?;
            let ticket = self.ticket()?;
            let target = targets.CreateDocumentPackageTargetForPrintJob(
                &self.printer,
                &HSTRING::from(name),
                output,
                ticket.as_ref(),
            )?;
            let status = Status::follow(&target)?;
            let imaging: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let control = drawing.CreatePrintControl(&imaging, &target, None)?;

            for number in (0..document.PageCount()?).filter(|number| self.wants(number + 1)) {
                let page = document.GetPage(number)?;
                let size = page.Size()?;
                let record = |draw: &dyn Fn() -> Result<()>| -> Result<ID2D1CommandList> {
                    let list = context.CreateCommandList()?;
                    context.SetTarget(&list);
                    context.BeginDraw();
                    let drawn = draw();
                    context.EndDraw(None, None)?;
                    context.SetTarget(None);
                    list.Close()?;
                    drawn.map(|()| list)
                };
                let large = PDF_RENDER_PARAMS {
                    DestinationWidth: (size.Width * SCALE) as u32,
                    DestinationHeight: (size.Height * SCALE) as u32,
                    IgnoreHighContrast: true,
                    ..Default::default()
                };
                let large =
                    record(&|| renderer.RenderPageToDeviceContext(&page, &context, Some(&large)))?;
                let list = record(&|| {
                    context.SetTransform(&Matrix3x2::scale(1. / SCALE, 1. / SCALE));
                    let mode = D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC;
                    context.DrawImage(
                        &large,
                        None,
                        None,
                        mode,
                        Common::D2D1_COMPOSITE_MODE_SOURCE_OVER,
                    );
                    context.SetTransform(&Matrix3x2::identity());
                    Ok(())
                })?;
                let size = Common::D2D_SIZE_F {
                    width: size.Width,
                    height: size.Height,
                };
                control.AddPage(&list, size, None, None, None)?;
            }
            control.Close()?;
            status.wait()
        }
    }
}

unsafe fn device() -> Result<ID3D11Device> {
    let mut last = E_FAIL.into();
    // The software device keeps printing possible where the graphics driver fails.
    for kind in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
        let mut device = None;
        let created = unsafe {
            D3D11CreateDevice(
                None,
                kind,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )
        };
        match (created, device) {
            (Ok(()), Some(device)) => return Ok(device),
            (Err(error), _) => last = error,
            _ => {}
        }
    }
    Err(last)
}

/// Tells when the print system finished with the job, or why it failed.
struct Status {
    point: IConnectionPoint,
    cookie: u32,
    changes: Receiver<(PrintDocumentPackageCompletion, HRESULT)>,
}

impl Status {
    unsafe fn follow(target: &IPrintDocumentPackageTarget) -> Result<Self> {
        unsafe {
            let (sender, changes) = channel();
            let points: IConnectionPointContainer = target.cast()?;
            let point = points.FindConnectionPoint(&IPrintDocumentPackageStatusEvent::IID)?;
            let listener: IPrintDocumentPackageStatusEvent = Listener(sender).into();
            let cookie = point.Advise(&listener)?;
            Ok(Self {
                point,
                cookie,
                changes,
            })
        }
    }

    fn wait(self) -> Result<()> {
        loop {
            match self.changes.recv_timeout(Duration::from_secs(300)) {
                Ok((PrintDocumentPackageCompletion_Completed, _)) => return Ok(()),
                Ok((PrintDocumentPackageCompletion_Failed, code)) => {
                    return Err(if code.is_err() { code } else { E_FAIL }.into());
                }
                Ok((PrintDocumentPackageCompletion_Canceled, _)) => {
                    return Err(E_ABORT.into());
                }
                Ok(_) => {}
                Err(_) => return Err(RPC_E_TIMEOUT.into()),
            }
        }
    }
}

impl Drop for Status {
    fn drop(&mut self) {
        let _ = unsafe { self.point.Unadvise(self.cookie) };
    }
}

#[implement(IPrintDocumentPackageStatusEvent, IDispatch)]
struct Listener(Sender<(PrintDocumentPackageCompletion, HRESULT)>);

impl IPrintDocumentPackageStatusEvent_Impl for Listener_Impl {
    fn PackageStatusUpdated(&self, status: *const PrintDocumentPackageStatus) -> Result<()> {
        if let Some(status) = unsafe { status.as_ref() } {
            let _ = self.0.send((status.Completion, status.PackageStatus));
        }
        Ok(())
    }
}

/// The interface derives from `IDispatch`; the print system calls it directly.
impl IDispatch_Impl for Listener_Impl {
    fn GetTypeInfoCount(&self) -> Result<u32> {
        Ok(0)
    }
    fn GetTypeInfo(&self, _: u32, _: u32) -> Result<ITypeInfo> {
        Err(E_NOTIMPL.into())
    }
    fn GetIDsOfNames(
        &self,
        _: *const GUID,
        _: *const PCWSTR,
        _: u32,
        _: u32,
        _: *mut i32,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn Invoke(
        &self,
        _: i32,
        _: *const GUID,
        _: u32,
        _: DISPATCH_FLAGS,
        _: *const DISPPARAMS,
        _: *mut VARIANT,
        _: *mut EXCEPINFO,
        _: *mut u32,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}
