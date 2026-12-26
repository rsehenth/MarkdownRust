"""Reads an exported PDF with a tool that shares no code with the application.
usage: python tools/pdfcheck.py <file.pdf> [folder for page pictures]"""
import re
import sys

import pymupdf

document = pymupdf.open(sys.argv[1])
catalog = document.pdf_catalog()
print("pages", len(document), "| title", document.metadata["title"], "| language", document.xref_get_key(catalog, "Lang")[1])
print("tagged", document.xref_get_key(catalog, "MarkInfo")[1])
print("outline", [(level, text) for level, text, _ in document.get_toc()])
tags = {}
for number in range(1, document.xref_length()):
    kind = document.xref_get_key(number, "S")
    if document.xref_get_key(number, "K")[0] != "null" and kind[0] == "name":
        tags[kind[1]] = tags.get(kind[1], 0) + 1
print("tags", dict(sorted(tags.items())))
print("links", [link.get("uri") or f"page {link.get('page')}" for page in document for link in page.get_links()][:12])
fonts = {font[3].split("+")[-1] for page in document for font in page.get_fonts()}
print("fonts", sorted(fonts))
text = "\n".join(page.get_text() for page in document)
print("missing glyphs", len(re.findall("\ufffd", text)))
if len(sys.argv) > 2:
    for page in document:
        page.get_pixmap(dpi=70).save(f"{sys.argv[2]}/page{page.number + 1}.png")
