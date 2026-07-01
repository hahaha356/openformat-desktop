# Bundled Tools

OpenFormat Desktop looks here before falling back to system PATH.

Recommended layout:

```text
tools/
  bin/
    ffmpeg.exe
    ffprobe.exe
    magick.exe
    pandoc.exe
    pdfinfo.exe
    pdftotext.exe
    pdftoppm.exe
    pdftohtml.exe
    tesseract.exe
    7z.exe
  libreoffice/
    program/
      soffice.exe
  calibre/
    ebook-convert.exe
```

Do not add large third-party binaries to Git without checking their licenses and redistribution terms.
