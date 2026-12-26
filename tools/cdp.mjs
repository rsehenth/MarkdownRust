// Minimal Chrome DevTools Protocol client over Node's built-in WebSocket.
export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

export async function connect(port, timeoutMs = 30_000) {
  const deadline = Date.now() + timeoutMs
  let target
  while (!target) {
    if (Date.now() > deadline) throw new Error(`No page on port ${port}`)
    try {
      const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()
      target = list.find((t) => t.type === 'page' && t.url.includes('index.html'))
    } catch { /* the port opens after the process starts */ }
    if (!target) await sleep(25)
  }
  const socket = new WebSocket(target.webSocketDebuggerUrl)
  await new Promise((resolve, reject) => {
    socket.onopen = resolve
    socket.onerror = reject
  })
  let id = 0
  const pending = new Map()
  const listeners = []
  socket.onmessage = ({ data }) => {
    const message = JSON.parse(data)
    if (message.id) {
      const { resolve, reject } = pending.get(message.id)
      pending.delete(message.id)
      message.error ? reject(new Error(message.error.message)) : resolve(message.result)
    } else listeners.forEach((listener) => listener(message))
  }
  const send = (method, params = {}) => new Promise((resolve, reject) => {
    pending.set(++id, { resolve, reject })
    setTimeout(() => reject(new Error(`${method} timed out`)), 40_000).unref()
    socket.send(JSON.stringify({ id, method, params }))
  })
  const evaluate = async (expression) => {
    const { result, exceptionDetails } = await send('Runtime.evaluate', {
      expression, awaitPromise: true, returnByValue: true
    })
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
    return result.value
  }
  return { target, send, evaluate, on: (listener) => listeners.push(listener), close: () => socket.close() }
}
