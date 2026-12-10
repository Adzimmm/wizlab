import ctypes as c,sys
sys.path.insert(0,'work/pdfium-runtime')
import pypdfium2 as p
lib=c.CDLL('work/PDFiumBridge-test.dylib')
lib.wiz_pdf_init.argtypes=[c.c_char_p];print('init',lib.wiz_pdf_init(b'work/pdfium-runtime/pypdfium2_raw/libpdfium.dylib'))
path=b'work/pdf-workspace-tests/Project brief.pdf'
doc=p.PdfDocument(path.decode());page=doc[0];text=page.get_textpage()
for i,o in enumerate(page.get_objects()):
 print(i,o.type,o.get_bounds(),o.get_matrix())
 if o.type==1:
  raw=p.raw;size=raw.FPDFTextObj_GetText(o,text,None,0);buf=(c.c_ushort*(size//2))();raw.FPDFTextObj_GetText(o,text,buf,size);print(bytes(buf).decode('utf-16-le'))
lib.wiz_pdf_text.argtypes=[c.c_char_p,c.c_char_p,c.c_int,c.c_int,c.POINTER(c.c_ushort),c.c_char_p,c.c_float,c.c_int,c.c_int,c.c_int]
txt='WizLab Edited'.encode('utf-16-le')+b'\0\0';buf=(c.c_ushort*(len(txt)//2)).from_buffer_copy(txt)
print('write',lib.wiz_pdf_text(path,b'work/debug-edited.pdf',0,1,buf,b'Helvetica',24,0,0,0))
doc2=p.PdfDocument('work/debug-edited.pdf');print(repr(doc2[0].get_textpage().get_text_range()))
