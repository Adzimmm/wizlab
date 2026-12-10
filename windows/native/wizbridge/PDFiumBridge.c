#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#define RTLD_NOW 0
#define RTLD_LOCAL 0
/* PDFium is loaded from a UTF-8 path, so install folders with any letters work. */
static void* dlopen(const char* path,int flags){(void)flags;int n=MultiByteToWideChar(CP_UTF8,0,path,-1,NULL,0);if(n<=0)return NULL;wchar_t* w=(wchar_t*)malloc(sizeof(wchar_t)*n);MultiByteToWideChar(CP_UTF8,0,path,-1,w,n);HMODULE h=LoadLibraryW(w);free(w);return (void*)h;}
static void* dlsym(void* lib,const char* name){return (void*)GetProcAddress((HMODULE)lib,name);}
#else
#include <dlfcn.h>
#endif
typedef void* H;
typedef struct {float a,b,c,d,e,f;} Matrix;
#define API(ret,name,args) static ret (*name) args
API(void,FPDF_InitLibrary,(void));API(H,FPDF_LoadDocument,(const char*,const char*));API(void,FPDF_CloseDocument,(H));API(H,FPDF_LoadPage,(H,int));API(void,FPDF_ClosePage,(H));API(int,FPDFPage_CountObjects,(H));API(H,FPDFPage_GetObject,(H,int));API(int,FPDFPageObj_GetType,(H));API(int,FPDFPageObj_GetBounds,(H,float*,float*,float*,float*));API(int,FPDFPageObj_GetMatrix,(H,Matrix*));API(int,FPDFPageObj_SetMatrix,(H,const Matrix*));API(void,FPDFPageObj_Transform,(H,double,double,double,double,double,double));API(int,FPDFPage_RemoveObject,(H,H));API(void,FPDFPageObj_Destroy,(H));API(void,FPDFPage_InsertObject,(H,H));API(int,FPDFPage_GenerateContent,(H));API(H,FPDFText_LoadPage,(H));API(void,FPDFText_ClosePage,(H));API(unsigned long,FPDFTextObj_GetText,(H,H,uint16_t*,unsigned long));API(int,FPDFTextObj_GetFontSize,(H,float*));API(H,FPDFPageObj_NewTextObj,(H,const char*,float));API(int,FPDFText_SetText,(H,const uint16_t*));API(int,FPDFPageObj_SetFillColor,(H,unsigned int,unsigned int,unsigned int,unsigned int));API(int,FPDF_SaveAsCopy,(H,void*,unsigned long));API(H,FPDFPageObj_NewImageObj,(H));API(H,FPDFBitmap_CreateEx,(int,int,int,void*,int));API(void,FPDFBitmap_Destroy,(H));API(int,FPDFImageObj_SetBitmap,(H*,int,H,H));
API(int,FPDFPageObj_GetFillColor,(H,unsigned int*,unsigned int*,unsigned int*,unsigned int*));API(int,FPDFPageObj_GetStrokeColor,(H,unsigned int*,unsigned int*,unsigned int*,unsigned int*));API(int,FPDFPageObj_SetStrokeColor,(H,unsigned int,unsigned int,unsigned int,unsigned int));
API(int,FPDF_GetPageCount,(H));API(H,FPDFPageObj_CreateNewRect,(float,float,float,float));API(int,FPDFPath_SetDrawMode,(H,int,int));
// 2.4.7: original fonts, nested form objects and CoreGraphics patches. Loaded optionally; callers check wiz_pdf_features().
API(H,FPDFTextObj_GetFont,(H));API(size_t,FPDFFont_GetBaseFontName,(H,char*,size_t));API(size_t,FPDFFont_GetFamilyName,(H,char*,size_t));
API(int,FPDFFont_GetFlags,(H));API(int,FPDFFont_GetWeight,(H));API(int,FPDFFont_GetItalicAngle,(H,int*));API(int,FPDFFont_GetIsEmbedded,(H));
API(H,FPDFFont_GetGlyphPath,(H,uint32_t,float));API(int,FPDFGlyphPath_CountGlyphSegments,(H));API(H,FPDFGlyphPath_GetGlyphPathSegment,(H,int));
API(int,FPDFPathSegment_GetPoint,(H,float*,float*));API(int,FPDFFont_GetGlyphWidth,(H,uint32_t,float,float*));API(int,FPDFTextObj_GetTextRenderMode,(H));
API(int,FPDFFormObj_CountObjects,(H));API(H,FPDFFormObj_GetObject,(H,unsigned long));API(int,FPDFFormObj_RemoveObject,(H,H));
API(H,FPDF_LoadMemDocument,(const void*,int,const char*));API(H,FPDF_NewXObjectFromPage,(H,H,int));API(void,FPDF_CloseXObject,(H));
API(H,FPDF_NewFormObjectFromXObject,(H));API(void,FPDFPageObj_TransformClipPath,(H,double,double,double,double,double,double));API(int,FPDFPage_InsertObjectAtIndex,(H,H,size_t));API(int,FPDFImageObj_GetImagePixelSize,(H,unsigned int*,unsigned int*));
static void* wiz_lib=0;
#define OPT(name) name=dlsym(wiz_lib,#name)
#define LOAD(name) name=dlsym(lib,#name);if(!name)return 0
int wiz_pdf_init(const char* path){static void* lib=0;if(lib)return 1;lib=dlopen(path,RTLD_NOW|RTLD_LOCAL);if(!lib)return 0;wiz_lib=lib;
OPT(FPDFTextObj_GetFont);OPT(FPDFFont_GetBaseFontName);OPT(FPDFFont_GetFamilyName);OPT(FPDFFont_GetFlags);OPT(FPDFFont_GetWeight);OPT(FPDFFont_GetItalicAngle);OPT(FPDFFont_GetIsEmbedded);
OPT(FPDFFont_GetGlyphPath);OPT(FPDFGlyphPath_CountGlyphSegments);OPT(FPDFGlyphPath_GetGlyphPathSegment);OPT(FPDFPathSegment_GetPoint);OPT(FPDFFont_GetGlyphWidth);OPT(FPDFTextObj_GetTextRenderMode);
OPT(FPDFFormObj_CountObjects);OPT(FPDFFormObj_GetObject);OPT(FPDFFormObj_RemoveObject);OPT(FPDF_LoadMemDocument);OPT(FPDF_NewXObjectFromPage);OPT(FPDF_CloseXObject);
OPT(FPDF_NewFormObjectFromXObject);OPT(FPDFPageObj_TransformClipPath);OPT(FPDFPage_InsertObjectAtIndex);OPT(FPDFImageObj_GetImagePixelSize);
LOAD(FPDF_GetPageCount);LOAD(FPDFPageObj_CreateNewRect);LOAD(FPDFPath_SetDrawMode);LOAD(FPDFPageObj_GetFillColor);LOAD(FPDFPageObj_GetStrokeColor);LOAD(FPDFPageObj_SetStrokeColor);LOAD(FPDF_InitLibrary);LOAD(FPDF_LoadDocument);LOAD(FPDF_CloseDocument);LOAD(FPDF_LoadPage);LOAD(FPDF_ClosePage);LOAD(FPDFPage_CountObjects);LOAD(FPDFPage_GetObject);LOAD(FPDFPageObj_GetType);LOAD(FPDFPageObj_GetBounds);LOAD(FPDFPageObj_GetMatrix);LOAD(FPDFPageObj_SetMatrix);LOAD(FPDFPageObj_Transform);LOAD(FPDFPage_RemoveObject);LOAD(FPDFPageObj_Destroy);LOAD(FPDFPage_InsertObject);LOAD(FPDFPage_GenerateContent);LOAD(FPDFText_LoadPage);LOAD(FPDFText_ClosePage);LOAD(FPDFTextObj_GetText);LOAD(FPDFTextObj_GetFontSize);LOAD(FPDFPageObj_NewTextObj);LOAD(FPDFText_SetText);LOAD(FPDFPageObj_SetFillColor);LOAD(FPDF_SaveAsCopy);LOAD(FPDFPageObj_NewImageObj);LOAD(FPDFBitmap_CreateEx);LOAD(FPDFBitmap_Destroy);LOAD(FPDFImageObj_SetBitmap);FPDF_InitLibrary();return 1;}
typedef struct {int version;int (*write)(void*,const void*,unsigned long);FILE* file;} Writer;
static int write_block(void* user,const void* data,unsigned long size){return fwrite(data,1,size,((Writer*)user)->file)==size;}
static int save(H doc,H page,const char* output){for(int i=0;i<FPDFPage_CountObjects(page);i++){H obj=FPDFPage_GetObject(page,i);unsigned int r,g,b,a;if(FPDFPageObj_GetFillColor(obj,&r,&g,&b,&a))FPDFPageObj_SetFillColor(obj,r,g,b,a);if(FPDFPageObj_GetStrokeColor(obj,&r,&g,&b,&a))FPDFPageObj_SetStrokeColor(obj,r,g,b,a);}
if(!FPDFPage_GenerateContent(page))return 0;Writer w={1,write_block,fopen(output,"wb")};if(!w.file)return 0;int ok=FPDF_SaveAsCopy(doc,&w,2);fclose(w.file);return ok;}
// Result: [index,type,left,bottom,right,top,fontSize]. No mutation during inspection.
int wiz_pdf_pick(const char* input,int index,double x,double y,double* result,uint16_t* text,int capacity){H doc=FPDF_LoadDocument(input,NULL);if(!doc)return 0;H page=FPDF_LoadPage(doc,index);if(!page){FPDF_CloseDocument(doc);return 0;}H chosen=0;int found=-1;double area=1e30;float box[4]={0};
for(int i=0;i<FPDFPage_CountObjects(page);i++){H o=FPDFPage_GetObject(page,i);int type=FPDFPageObj_GetType(o);float l,b,r,t;if((type==1||type==3)&&FPDFPageObj_GetBounds(o,&l,&b,&r,&t)&&x>=l&&x<=r&&y>=b&&y<=t){double a=(r-l)*(t-b);if(a<area){chosen=o;found=i;area=a;box[0]=l;box[1]=b;box[2]=r;box[3]=t;}}}
if(chosen){result[0]=found;result[1]=FPDFPageObj_GetType(chosen);for(int j=0;j<4;j++)result[j+2]=box[j];float size=12;FPDFTextObj_GetFontSize(chosen,&size);Matrix m;if(FPDFPageObj_GetMatrix(chosen,&m))size*=hypotf(m.a,m.b);result[6]=size;if(result[1]==1){H tp=FPDFText_LoadPage(page);unsigned long required=FPDFTextObj_GetText(chosen,tp,NULL,0);if(required>(unsigned long)capacity*2){chosen=0;}else{FPDFTextObj_GetText(chosen,tp,text,capacity*2);}FPDFText_ClosePage(tp);}}
FPDF_ClosePage(page);FPDF_CloseDocument(doc);return chosen!=0;}
// Replace actual text object. Existing object is removed, never painted over.
int wiz_pdf_text(const char* input,const char* output,int pageIndex,int objectIndex,const uint16_t* text,const char* font,float size,int red,int green,int blue){H doc=FPDF_LoadDocument(input,NULL);if(!doc)return 0;H page=FPDF_LoadPage(doc,pageIndex);int ok=0;if(page){H old=FPDFPage_GetObject(page,objectIndex);Matrix matrix;if(old&&FPDFPageObj_GetType(old)==1&&FPDFPageObj_GetMatrix(old,&matrix)){double factor=hypot(matrix.a,matrix.b);if(factor>0){matrix.a/=factor;matrix.b/=factor;matrix.c/=factor;matrix.d/=factor;}H obj=FPDFPageObj_NewTextObj(doc,font,size);if(obj&&FPDFText_SetText(obj,text)&&FPDFPageObj_SetMatrix(obj,&matrix)){FPDFPageObj_SetFillColor(obj,red,green,blue,255);if(FPDFPage_RemoveObject(page,old)){FPDFPageObj_Destroy(old);FPDFPage_InsertObject(page,obj);obj=0;ok=save(doc,page,output);}}if(obj)FPDFPageObj_Destroy(obj);}FPDF_ClosePage(page);}FPDF_CloseDocument(doc);return ok;}
int wiz_pdf_transform(const char* input,const char* output,int pageIndex,int objectIndex,double dx,double dy,double scale,double degrees,int remove){H doc=FPDF_LoadDocument(input,NULL);if(!doc)return 0;H page=FPDF_LoadPage(doc,pageIndex);int ok=0;if(page){H obj=FPDFPage_GetObject(page,objectIndex);if(obj){if(remove){if(FPDFPage_RemoveObject(page,obj)){FPDFPageObj_Destroy(obj);ok=save(doc,page,output);}}else{float l,b,r,t;if(FPDFPageObj_GetBounds(obj,&l,&b,&r,&t)){double cx=(l+r)/2,cy=(b+t)/2,a=scale*cos(degrees*M_PI/180),q=scale*sin(degrees*M_PI/180);FPDFPageObj_Transform(obj,a,q,-q,a,cx+dx-a*cx+q*cy,cy+dy-q*cx-a*cy);ok=save(doc,page,output);}}}FPDF_ClosePage(page);}FPDF_CloseDocument(doc);return ok;}
int wiz_pdf_image(const char* input,const char* output,int pageIndex,int objectIndex,void* pixels,int width,int height){H doc=FPDF_LoadDocument(input,NULL);if(!doc)return 0;H page=FPDF_LoadPage(doc,pageIndex);int ok=0;if(page){Matrix matrix={200,0,0,150,60,60};H old=objectIndex>=0?FPDFPage_GetObject(page,objectIndex):0;if(old&&!FPDFPageObj_GetMatrix(old,&matrix)){FPDF_ClosePage(page);FPDF_CloseDocument(doc);return 0;}H bitmap=FPDFBitmap_CreateEx(width,height,4,pixels,width*4);H obj=FPDFPageObj_NewImageObj(doc);if(bitmap&&obj&&FPDFImageObj_SetBitmap(NULL,0,obj,bitmap)&&FPDFPageObj_SetMatrix(obj,&matrix)){if(!old||FPDFPage_RemoveObject(page,old)){if(old)FPDFPageObj_Destroy(old);FPDFPage_InsertObject(page,obj);obj=0;ok=save(doc,page,output);}}if(obj)FPDFPageObj_Destroy(obj);if(bitmap)FPDFBitmap_Destroy(bitmap);FPDF_ClosePage(page);}FPDF_CloseDocument(doc);return ok;}
// OCR text on scanned pages has no text object to replace. The recognised line area of the scan is filled with its
// sampled background colour, then a real, selectable text object is written at the line's baseline.
int wiz_pdf_cover_text(const char* input,const char* output,int pageIndex,double l,double b,double r,double t,int backRed,int backGreen,int backBlue,const uint16_t* text,const char* font,float size,int red,int green,int blue){H doc=FPDF_LoadDocument(input,NULL);if(!doc)return 0;H page=FPDF_LoadPage(doc,pageIndex);int ok=0;if(page){H rect=FPDFPageObj_CreateNewRect((float)l,(float)b,(float)(r-l),(float)(t-b));H obj=FPDFPageObj_NewTextObj(doc,font,size);
if(rect&&obj&&FPDFPath_SetDrawMode(rect,1,0)&&FPDFPageObj_SetFillColor(rect,backRed,backGreen,backBlue,255)&&FPDFText_SetText(obj,text)){Matrix m={1,0,0,1,(float)l,(float)(b+(t-b-size)/2+size*0.22)};if(FPDFPageObj_SetMatrix(obj,&m)){FPDFPageObj_SetFillColor(obj,red,green,blue,255);FPDFPage_InsertObject(page,rect);rect=0;FPDFPage_InsertObject(page,obj);obj=0;ok=save(doc,page,output);}}
if(rect)FPDFPageObj_Destroy(rect);if(obj)FPDFPageObj_Destroy(obj);FPDF_ClosePage(page);}FPDF_CloseDocument(doc);return ok;}
// ---------------------------------------------------------------------------------------------------------------
// 2.4.7 helpers. Matrices use the PDF row-vector convention: (x,y) -> (a*x + c*y + e, b*x + d*y + f).
typedef struct { double a,b,c,d,e,f; } M6;
static const M6 M6_ID={1,0,0,1,0,0};
/// m applied first, then n.
static M6 m6_then(M6 m,M6 n){M6 r={m.a*n.a+m.b*n.c,m.a*n.b+m.b*n.d,m.c*n.a+m.d*n.c,m.c*n.b+m.d*n.d,m.e*n.a+m.f*n.c+n.e,m.e*n.b+m.f*n.d+n.f};return r;}
static void m6_rect(M6 m,double l,double b,double r,double t,double* out){double xs[4]={l,r,l,r},ys[4]={b,b,t,t};out[0]=out[1]=1e30;out[2]=out[3]=-1e30;
 for(int i=0;i<4;i++){double x=m.a*xs[i]+m.c*ys[i]+m.e,y=m.b*xs[i]+m.d*ys[i]+m.f;if(x<out[0])out[0]=x;if(y<out[1])out[1]=y;if(x>out[2])out[2]=x;if(y>out[3])out[3]=y;}}
static M6 m6_of(H obj){Matrix m;if(FPDFPageObj_GetMatrix(obj,&m)){M6 r={m.a,m.b,m.c,m.d,m.e,m.f};return r;}return M6_ID;}
/// Bit 1: original-font editing. 2: nested form objects. 4: CoreGraphics patches. 8: removal inside forms. 16: render modes.
int wiz_pdf_features(void){return (FPDFTextObj_GetFont&&FPDFFont_GetBaseFontName&&FPDFFont_GetGlyphPath&&FPDFGlyphPath_CountGlyphSegments&&FPDFGlyphPath_GetGlyphPathSegment&&FPDFPathSegment_GetPoint&&FPDFFont_GetGlyphWidth&&FPDFFont_GetIsEmbedded?1:0)
 |(FPDFFormObj_CountObjects&&FPDFFormObj_GetObject?2:0)|(FPDF_LoadMemDocument&&FPDF_NewXObjectFromPage&&FPDF_CloseXObject&&FPDF_NewFormObjectFromXObject?4:0)|(FPDFFormObj_RemoveObject?8:0)|(FPDFTextObj_GetTextRenderMode?16:0);}
/// Invisible text: render mode 3 or a fully transparent fill, as used by OCR text layers over scans and images.
static int is_invisible_text(H o){if(FPDFPageObj_GetType(o)!=1)return 0;if(FPDFTextObj_GetTextRenderMode&&FPDFTextObj_GetTextRenderMode(o)==3)return 1;unsigned int r,g,b,a;if(FPDFPageObj_GetFillColor(o,&r,&g,&b,&a)&&a==0)return 1;return 0;}
static int form_count(H form){return FPDFFormObj_CountObjects&&FPDFFormObj_GetObject?FPDFFormObj_CountObjects(form):0;}
static H child_at(H page,H form,int i){return form?FPDFFormObj_GetObject(form,(unsigned long)i):FPDFPage_GetObject(page,i);}
/// Object addressed by idx[0] on the page and idx[1..depth] inside nested form objects. toPage maps the object's parent space to the page.
static H object_at(H page,int depth,const int* idx,M6* toPage,H* parent){H obj=FPDFPage_GetObject(page,idx[0]);M6 acc=M6_ID;H par=0;
 for(int d=1;d<=depth&&obj;d++){if(FPDFPageObj_GetType(obj)!=5||!FPDFFormObj_GetObject)return 0;acc=m6_then(m6_of(obj),acc);par=obj;obj=FPDFFormObj_GetObject(obj,(unsigned long)idx[d]);}
 if(toPage)*toPage=acc;if(parent)*parent=par;return obj;}

// Object outlines for the editor: [page,type,left,bottom,right,top,pixelWidth,pixelHeight] per text (1), image (3) or
// invisible OCR text (7) object, including objects nested in form XObjects, in page space.
static void boxes_visit(H page,H form,int depth,M6 toPage,int p,double* out,int capacity,int* n){
 int count=form?form_count(form):FPDFPage_CountObjects(page);
 for(int i=0;i<count&&*n<capacity;i++){H o=child_at(page,form,i);if(!o)continue;int type=FPDFPageObj_GetType(o);
  if(type==5){if(depth<3)boxes_visit(page,o,depth+1,m6_then(m6_of(o),toPage),p,out,capacity,n);continue;}
  if(type!=1&&type!=3)continue;float l,b,r,t;if(!FPDFPageObj_GetBounds(o,&l,&b,&r,&t))continue;double box[4];m6_rect(toPage,l,b,r,t,box);
  unsigned int w=0,h=0;if(type==3&&FPDFImageObj_GetImagePixelSize)FPDFImageObj_GetImagePixelSize(o,&w,&h);
  double* v=out+(*n)*8;v[0]=p;v[1]=(type==1&&is_invisible_text(o))?7:type;v[2]=box[0];v[3]=box[1];v[4]=box[2];v[5]=box[3];v[6]=w;v[7]=h;(*n)++;}}
int wiz_pdf_boxes(const char* input,double* out,int capacity){H doc=FPDF_LoadDocument(input,NULL);if(!doc)return -1;int n=0,pages=FPDF_GetPageCount(doc);
 for(int p=0;p<pages&&n<capacity;p++){H page=FPDF_LoadPage(doc,p);if(!page)continue;boxes_visit(page,0,0,M6_ID,p,out,capacity,&n);FPDF_ClosePage(page);}
 FPDF_CloseDocument(doc);return n;}

// Picks the smallest text or image object under (x,y), searching nested form XObjects too.
typedef struct { double x,y,area; H obj; int depth; int idx[4]; M6 toPage; double box[4]; } Pick;
static void pick_visit(H page,H form,int depth,int* idx,M6 toPage,Pick* st){
 int count=form?form_count(form):FPDFPage_CountObjects(page);
 for(int i=0;i<count;i++){H o=child_at(page,form,i);if(!o)continue;int type=FPDFPageObj_GetType(o);idx[depth]=i;
  if(type==5){if(depth<3)pick_visit(page,o,depth+1,idx,m6_then(m6_of(o),toPage),st);continue;}
  if(type!=1&&type!=3)continue;float l,b,r,t;if(!FPDFPageObj_GetBounds(o,&l,&b,&r,&t))continue;double box[4];m6_rect(toPage,l,b,r,t,box);
  if(st->x>=box[0]&&st->x<=box[2]&&st->y>=box[1]&&st->y<=box[3]){double a=(box[2]-box[0])*(box[3]-box[1]);
   if(a<st->area){st->area=a;st->obj=o;st->depth=depth;memcpy(st->idx,idx,sizeof st->idx);st->toPage=toPage;memcpy(st->box,box,sizeof st->box);}}}}
// v (32 doubles): [0]depth [1..4]path [5]type [6..9]page box l,b,r,t [10]effective size [11]Tf size [12..15]fill RGBA [16]render mode
// [17]invisible [18..23]page-space matrix [24]font flags [25]weight [26]italic angle [27]embedded [28,29]image pixels [30]top form holds only text
int wiz_pdf_pick2(const char* input,int index,double x,double y,double* v,uint16_t* text,int capacity,char* font,int fontCap){
 H doc=FPDF_LoadDocument(input,NULL);if(!doc)return 0;H page=FPDF_LoadPage(doc,index);if(!page){FPDF_CloseDocument(doc);return 0;}
 Pick st;memset(&st,0,sizeof st);st.x=x;st.y=y;st.area=1e30;int idx[4]={0,0,0,0};pick_visit(page,0,0,idx,M6_ID,&st);int ok=0;
 for(int i=0;i<32;i++)v[i]=0;if(font&&fontCap>0)font[0]=0;if(text&&capacity>0)text[0]=0;
 if(st.obj){H o=st.obj;int type=FPDFPageObj_GetType(o);v[0]=st.depth;for(int i=0;i<4;i++)v[1+i]=st.idx[i];v[5]=type;for(int i=0;i<4;i++)v[6+i]=st.box[i];
  M6 m=m6_then(m6_of(o),st.toPage);v[18]=m.a;v[19]=m.b;v[20]=m.c;v[21]=m.d;v[22]=m.e;v[23]=m.f;
  unsigned int r=0,g=0,b=0,a=255;if(FPDFPageObj_GetFillColor(o,&r,&g,&b,&a)){v[12]=r;v[13]=g;v[14]=b;v[15]=a;}else v[15]=255;
  if(type==1){float size=12;FPDFTextObj_GetFontSize(o,&size);v[11]=size;v[10]=size*hypot(m.a,m.b);v[16]=FPDFTextObj_GetTextRenderMode?FPDFTextObj_GetTextRenderMode(o):0;v[17]=is_invisible_text(o);
   H tp=FPDFText_LoadPage(page);unsigned long required=tp?FPDFTextObj_GetText(o,tp,NULL,0):0;if(tp&&required>0&&required<=(unsigned long)capacity*2){FPDFTextObj_GetText(o,tp,text,(unsigned long)capacity*2);ok=1;}if(tp)FPDFText_ClosePage(tp);
   H f=FPDFTextObj_GetFont?FPDFTextObj_GetFont(o):0;
   if(f){if(FPDFFont_GetBaseFontName&&font&&fontCap>0){size_t n=FPDFFont_GetBaseFontName(f,font,(size_t)fontCap);if(n==0||n>(size_t)fontCap)font[0]=0;}
    if(FPDFFont_GetFlags)v[24]=FPDFFont_GetFlags(f);if(FPDFFont_GetWeight)v[25]=FPDFFont_GetWeight(f);int ang=0;if(FPDFFont_GetItalicAngle&&FPDFFont_GetItalicAngle(f,&ang))v[26]=ang;if(FPDFFont_GetIsEmbedded)v[27]=FPDFFont_GetIsEmbedded(f);}}
  else{ok=1;unsigned int w=0,h=0;if(FPDFImageObj_GetImagePixelSize&&FPDFImageObj_GetImagePixelSize(o,&w,&h)){v[28]=w;v[29]=h;}}
  // A WizLab text patch: a small form with one line of text and at most its underline/strikethrough bars.
  if(st.depth>0){H top=FPDFPage_GetObject(page,st.idx[0]);int n=form_count(top),own=n>0&&n<=4,texts=0;for(int i=0;i<n;i++){H c=FPDFFormObj_GetObject(top,(unsigned long)i);int t=c?FPDFPageObj_GetType(c):0;if(t==1)texts++;else if(t!=2)own=0;}v[30]=own&&texts==1;}}
 FPDF_ClosePage(page);FPDF_CloseDocument(doc);return ok;}

// Characters already drawn with `font` anywhere in the document. A subset font is only known to contain these glyphs.
static void used_visit(H page,H form,int depth,H tp,H font,uint8_t* used){int count=form?form_count(form):FPDFPage_CountObjects(page);static uint16_t buf[16384];
 for(int i=0;i<count;i++){H o=child_at(page,form,i);if(!o)continue;int t=FPDFPageObj_GetType(o);
  if(t==5){if(depth<3)used_visit(page,o,depth+1,tp,font,used);continue;}
  if(t!=1||FPDFTextObj_GetFont(o)!=font)continue;unsigned long n=FPDFTextObj_GetText(o,tp,NULL,0);if(n<2||n>sizeof buf)continue;FPDFTextObj_GetText(o,tp,buf,sizeof buf);for(unsigned long k=0;k+1<n/2;k++)used[buf[k]]=1;}}
static void used_page(H page,H font,uint8_t* used){H tp=FPDFText_LoadPage(page);if(!tp)return;used_visit(page,0,0,tp,font,used);FPDFText_ClosePage(tp);}
static int subset_name(const char* n){if(strlen(n)<8||n[6]!='+')return 0;for(int i=0;i<6;i++)if(n[i]<'A'||n[i]>'Z')return 0;return 1;}
static int glyph_signature(H font,uint32_t ch,float* sig,int cap){H p=FPDFFont_GetGlyphPath(font,ch,1000);if(!p)return -1;int n=FPDFGlyphPath_CountGlyphSegments(p);
 for(int i=0;i<n&&i*2+1<cap;i++){H s=FPDFGlyphPath_GetGlyphPathSegment(p,i);float x=0,y=0;if(s)FPDFPathSegment_GetPoint(s,&x,&y);sig[i*2]=x;sig[i*2+1]=y;}return n;}
/// Whether every character can be drawn by the PDF's own font, so the replacement keeps the original typeface exactly.
static int font_covers(H doc,H page,int pageIndex,H font,const uint16_t* text){
 char name[256]={0};FPDFFont_GetBaseFontName(font,name,sizeof name);
 if(FPDFFont_GetIsEmbedded(font)&&subset_name(name)){uint8_t* used=calloc(65536,1);if(!used)return 0;used_page(page,font,used);int pages=FPDF_GetPageCount(doc);
  for(int p=0;p<pages&&p<300;p++){if(p==pageIndex)continue;H other=FPDF_LoadPage(doc,p);if(other){used_page(other,font,used);FPDF_ClosePage(other);}}
  int ok=1;for(const uint16_t* c=text;*c;c++){if(used[*c])continue;if(*c==32||*c==0xA0){float w=0;if(FPDFFont_GetGlyphWidth(font,*c,1000,&w)&&w>0)continue;}ok=0;break;}free(used);return ok;}
 float nd[64];int ndn=glyph_signature(font,0xE000,nd,64);
 for(const uint16_t* c=text;*c;c++){uint32_t ch=*c;if(ch>=0xD800&&ch<=0xDFFF)return 0;
  if(ch==32||ch==0xA0){float w=0;if(!FPDFFont_GetGlyphWidth(font,ch,1000,&w)||w<=0)return 0;continue;}
  float sg[64];int n=glyph_signature(font,ch,sg,64);if(n<=0)return 0;
  if(n==ndn){int same=1;for(int i=0;i<n*2&&i<64;i++)if(fabsf(sg[i]-nd[i])>0.01f){same=0;break;}if(same)return 0;}}
 return 1;}
// Replaces the text of a top-level text object in place: font, text state, position and graphics state stay as they are.
// Returns 1 on success, 2 when the PDF font lacks a glyph, 3 when unsupported (nested or engine too old), 0 on failure.
int wiz_pdf_settext(const char* input,const char* output,int pageIndex,int depth,int i0,int i1,int i2,int i3,const uint16_t* text,double sizeFactor,int setColor,int red,int green,int blue,int alpha,double* box){
 if(!(wiz_pdf_features()&1)||depth!=0)return 3;
 H doc=FPDF_LoadDocument(input,NULL);if(!doc)return 0;H page=FPDF_LoadPage(doc,pageIndex);int ok=0;
 if(page){int idx[4]={i0,i1,i2,i3};H o=object_at(page,depth,idx,NULL,NULL);H font=o&&FPDFPageObj_GetType(o)==1?FPDFTextObj_GetFont(o):0;
  if(!font)ok=3;else if(!font_covers(doc,page,pageIndex,font,text))ok=2;
  else if(FPDFText_SetText(o,text)){if(sizeFactor>0&&fabs(sizeFactor-1)>1e-6){Matrix m;if(FPDFPageObj_GetMatrix(o,&m)){m.a*=sizeFactor;m.b*=sizeFactor;m.c*=sizeFactor;m.d*=sizeFactor;FPDFPageObj_SetMatrix(o,&m);}}
   if(setColor)FPDFPageObj_SetFillColor(o,red,green,blue,alpha);
   float l,bb,r,t;if(box&&FPDFPageObj_GetBounds(o,&l,&bb,&r,&t)){box[0]=l;box[1]=bb;box[2]=r;box[3]=t;}
   ok=save(doc,page,output);}
  FPDF_ClosePage(page);}
 FPDF_CloseDocument(doc);return ok;}
static int mostly_inside(const double* box,double l,double b,double r,double t){double ix=fmin(box[2],r)-fmax(box[0],l),iy=fmin(box[3],t)-fmax(box[1],b);if(ix<=0||iy<=0)return 0;double a=(box[2]-box[0])*(box[3]-box[1]);return a<=0||ix*iy>=0.5*a;}
static void clear_invisible(H page,H form,int depth,M6 toPage,double l,double b,double r,double t,H keep){
 int count=form?form_count(form):FPDFPage_CountObjects(page);
 for(int i=count-1;i>=0;i--){H o=child_at(page,form,i);if(!o||o==keep)continue;int ty=FPDFPageObj_GetType(o);
  if(ty==5){if(depth<3)clear_invisible(page,o,depth+1,m6_then(m6_of(o),toPage),l,b,r,t,keep);continue;}
  if(!is_invisible_text(o))continue;float ol,ob,orr,ot;if(!FPDFPageObj_GetBounds(o,&ol,&ob,&orr,&ot))continue;double box[4];m6_rect(toPage,ol,ob,orr,ot,box);if(!mostly_inside(box,l,b,r,t))continue;
  // Only top-level objects are removed: removing inside a form makes PDFium rewrite that form without its text.
  if(!form&&FPDFPage_RemoveObject(page,o))FPDFPageObj_Destroy(o);}}
// Places page 0 of `patch` (a small PDF made with CoreGraphics: real text, or a repaired image area) as a form XObject with
// matrix a..f. The edited object at removeDepth/path is removed and the patch takes its place in the paint order.
// Invisible OCR text inside the clear rectangle is removed so search and selection match the new content.
int wiz_pdf_place(const char* input,const char* output,int pageIndex,int removeDepth,int r0,int r1,int r2,int r3,const void* patch,int patchLength,
                  double a,double b,double c,double d,double e,double f,double cl,double cb,double cr,double ct){
 if((wiz_pdf_features()&6)!=6)return 3;
 H doc=FPDF_LoadDocument(input,NULL);if(!doc)return 0;H src=FPDF_LoadMemDocument(patch,patchLength,NULL);if(!src){FPDF_CloseDocument(doc);return 0;}
 H page=FPDF_LoadPage(doc,pageIndex);int ok=0;
 if(page){H xobj=FPDF_NewXObjectFromPage(doc,src,0);H form=xobj?FPDF_NewFormObjectFromXObject(xobj):0;int good=form!=0,insertAt=-1;H old=0,parent=0;
  if(good){Matrix m={(float)a,(float)b,(float)c,(float)d,(float)e,(float)f};good=FPDFPageObj_SetMatrix(form,&m);}
  // Objects inside forms are never removed here (PDFium would rewrite the form without its text); callers move them
  // to the page with wiz_pdf_explode first.
  if(removeDepth>0)good=0;
  if(good&&removeDepth>=0){int idx[4]={r0,r1,r2,r3};old=object_at(page,removeDepth,idx,NULL,&parent);if(!old)good=0;}
  if(good&&cr>cl&&ct>cb)clear_invisible(page,0,0,M6_ID,cl,cb,cr,ct,old);
  if(good&&old){if(removeDepth==0){int n=FPDFPage_CountObjects(page);for(int i=0;i<n;i++)if(FPDFPage_GetObject(page,i)==old){insertAt=i;break;}if(FPDFPage_RemoveObject(page,old))FPDFPageObj_Destroy(old);else good=0;}
   else if(FPDFFormObj_RemoveObject(parent,old))FPDFPageObj_Destroy(old);else good=0;}
  if(good){if(insertAt>=0&&FPDFPage_InsertObjectAtIndex){if(!FPDFPage_InsertObjectAtIndex(page,form,(size_t)insertAt))FPDFPage_InsertObject(page,form);}else FPDFPage_InsertObject(page,form);form=0;ok=save(doc,page,output);}
  if(form)FPDFPageObj_Destroy(form);if(xobj)FPDF_CloseXObject(xobj);FPDF_ClosePage(page);}
 FPDF_CloseDocument(src);FPDF_CloseDocument(doc);return ok;}

// Places every page of `patch` as its own form XObject, page i with matrix m[6*i .. 6*i+5]. Used for picture edits: the
// repaired background where a picture was, and the picture at its new place, in one save.
int wiz_pdf_place_pages(const char* input,const char* output,int pageIndex,const void* patch,int patchLength,const double* m,int count){
 if((wiz_pdf_features()&4)!=4)return 3;
 H doc=FPDF_LoadDocument(input,NULL);if(!doc)return 0;H src=FPDF_LoadMemDocument(patch,patchLength,NULL);if(!src){FPDF_CloseDocument(doc);return 0;}
 H page=FPDF_LoadPage(doc,pageIndex);int ok=0;
 if(page){int good=count>0&&count<=FPDF_GetPageCount(src);H xobjs[16]={0};if(count>16)good=0;
  for(int i=0;good&&i<count;i++){xobjs[i]=FPDF_NewXObjectFromPage(doc,src,i);H form=xobjs[i]?FPDF_NewFormObjectFromXObject(xobjs[i]):0;
   Matrix mx={(float)m[i*6],(float)m[i*6+1],(float)m[i*6+2],(float)m[i*6+3],(float)m[i*6+4],(float)m[i*6+5]};
   if(!form||!FPDFPageObj_SetMatrix(form,&mx)){if(form)FPDFPageObj_Destroy(form);good=0;break;}FPDFPage_InsertObject(page,form);}
  if(good)ok=save(doc,page,output);
  for(int i=0;i<count&&i<16;i++)if(xobjs[i])FPDF_CloseXObject(xobjs[i]);FPDF_ClosePage(page);}
 FPDF_CloseDocument(src);FPDF_CloseDocument(doc);return ok;}

// ---------------------------------------------------------------------------------------------------------------
// Lines made of many text objects. Some PDFs (Canva, Figma, some printers) store every letter or word as its own text
// object. A click then picks the whole run: same font, size, colour and direction, on the same baseline, with gaps
// smaller than about one em. Runs in another font (a bold word) stay separate, so their style is kept.
typedef struct { int idx; double s0, s1; } Run;
static int run_cmp(const void* a,const void* b){double d=((const Run*)a)->s0-((const Run*)b)->s0;return d<0?-1:d>0?1:0;}
static int int_cmp(const void* a,const void* b){return *(const int*)a-*(const int*)b;}
// Same layout as wiz_pdf_pick2 for the leftmost object of the line, with the union bounds and the joined text.
// v[31] = number of objects; group[] = their top-level indices, ascending.
int wiz_pdf_pick_line(const char* input,int index,double x,double y,double* v,uint16_t* text,int capacity,char* font,int fontCap,int* group,int groupCap){
 int ok=wiz_pdf_pick2(input,index,x,y,v,text,capacity,font,fontCap);int depth=(int)v[0];v[31]=ok?1:0;if(ok&&group&&groupCap>0)group[0]=(int)v[1+depth];
 if(!ok||depth<0||depth>3||v[5]!=1||v[17]!=0||!(wiz_pdf_features()&1)||!group||groupCap<2)return ok;
 H doc=FPDF_LoadDocument(input,NULL);if(!doc)return ok;H page=FPDF_LoadPage(doc,index);if(!page){FPDF_CloseDocument(doc);return ok;}
 // The line is looked for among the objects that share the picked one's container: the page or the form that holds it.
 int path[4]={(int)v[1],(int)v[2],(int)v[3],(int)v[4]};H container=0;M6 toPage=M6_ID;
 if(depth>0){container=object_at(page,depth-1,path,&toPage,NULL);if(container&&FPDFPageObj_GetType(container)==5)toPage=m6_then(m6_of(container),toPage);else container=(H)-1;}
 int picked=path[depth];H o=container==(H)-1?0:child_at(page,container,picked);H font0=o?FPDFTextObj_GetFont(o):0;float fs=1;M6 m0=o?m6_then(m6_of(o),toPage):M6_ID;double k=hypot(m0.a,m0.b);
 int n=o?(container?form_count(container):FPDFPage_CountObjects(page)):0;Run* runs=n>0?malloc(sizeof(Run)*(size_t)n):NULL;int rn=0;
 if(o&&font0&&k>0&&runs&&FPDFTextObj_GetFontSize(o,&fs)){
  double size0=fs*k,ux=m0.a/k,uy=m0.b/k,nx=-uy,ny=ux,base0=m0.e*nx+m0.f*ny;unsigned int r0=0,g0=0,b0=0,a0=255;FPDFPageObj_GetFillColor(o,&r0,&g0,&b0,&a0);
  for(int i=0;i<n;i++){H q=child_at(page,container,i);if(!q||FPDFPageObj_GetType(q)!=1||is_invisible_text(q)||FPDFTextObj_GetFont(q)!=font0)continue;
   float fq=1;if(!FPDFTextObj_GetFontSize(q,&fq))continue;M6 mq=m6_then(m6_of(q),toPage);double kq=hypot(mq.a,mq.b);if(kq<=0||fabs(fq*kq-size0)>0.15*size0)continue;
   if(fabs(mq.a/kq-ux)>0.02||fabs(mq.b/kq-uy)>0.02||fabs(mq.e*nx+mq.f*ny-base0)>0.25*size0)continue;
   unsigned int r,g,b,a;if(FPDFPageObj_GetFillColor(q,&r,&g,&b,&a)&&(abs((int)r-(int)r0)>8||abs((int)g-(int)g0)>8||abs((int)b-(int)b0)>8))continue;
   float l,bb,rr,t;if(!FPDFPageObj_GetBounds(q,&l,&bb,&rr,&t))continue;double pb[4];m6_rect(toPage,l,bb,rr,t,pb);double xs[4]={pb[0],pb[2],pb[0],pb[2]},ys[4]={pb[1],pb[1],pb[3],pb[3]},s0=1e30,s1=-1e30;
   for(int j=0;j<4;j++){double s=xs[j]*ux+ys[j]*uy;if(s<s0)s0=s;if(s>s1)s1=s;}runs[rn].idx=i;runs[rn].s0=s0;runs[rn].s1=s1;rn++;}
  qsort(runs,(size_t)rn,sizeof(Run),run_cmp);int at=-1;for(int i=0;i<rn;i++)if(runs[i].idx==picked)at=i;
  if(at>=0){int lo=at,hi=at;double right=runs[at].s1,left=runs[at].s0,gap=0.9*size0;
   for(int i=at+1;i<rn;i++){if(runs[i].s0-right>gap)break;if(runs[i].s1>right)right=runs[i].s1;hi=i;}
   for(int i=at-1;i>=0;i--){if(left-runs[i].s1>gap)break;if(runs[i].s0<left)left=runs[i].s0;lo=i;}
   int count=hi-lo+1;
   if(count>1&&count<=groupCap){H tp=FPDFText_LoadPage(page);static uint16_t buf[8192];int pos=0;double end=-1e30;double box[4]={1e30,1e30,-1e30,-1e30};
    for(int i=lo;i<=hi;i++){H q=child_at(page,container,runs[i].idx);float l,bb,rr,t;if(FPDFPageObj_GetBounds(q,&l,&bb,&rr,&t)){double pb[4];m6_rect(toPage,l,bb,rr,t,pb);if(pb[0]<box[0])box[0]=pb[0];if(pb[1]<box[1])box[1]=pb[1];if(pb[2]>box[2])box[2]=pb[2];if(pb[3]>box[3])box[3]=pb[3];}
     unsigned long nb=tp?FPDFTextObj_GetText(q,tp,NULL,0):0;if(nb<2||nb>sizeof buf)continue;FPDFTextObj_GetText(q,tp,buf,sizeof buf);int len=(int)(nb/2)-1;
     // A visible gap between runs is a space, unless one of them already has it.
     if(pos>0&&runs[i].s0-end>0.18*size0&&text[pos-1]!=32&&buf[0]!=32&&pos<capacity-1)text[pos++]=32;
     for(int j=0;j<len&&pos<capacity-1;j++)text[pos++]=buf[j];if(runs[i].s1>end)end=runs[i].s1;}
    text[pos]=0;if(tp)FPDFText_ClosePage(tp);
    // Report the leftmost run (its matrix is where the line starts), the union bounds and every member.
    int first=runs[lo].idx;M6 mf=m6_then(m6_of(child_at(page,container,first)),toPage);
    for(int i=0;i<count;i++)group[i]=runs[lo+i].idx;qsort(group,(size_t)count,sizeof(int),int_cmp);
    v[1+depth]=first;v[6]=box[0];v[7]=box[1];v[8]=box[2];v[9]=box[3];v[18]=mf.a;v[19]=mf.b;v[20]=mf.c;v[21]=mf.d;v[22]=mf.e;v[23]=mf.f;v[31]=count;}}}
 if(runs)free(runs);FPDF_ClosePage(page);FPDF_CloseDocument(doc);return ok;}
static int handles_for(H page,const int* idx,int count,H* out,int cap){int n=0;for(int i=0;i<count&&n<cap;i++){H q=FPDFPage_GetObject(page,idx[i]);if(q)out[n++]=q;}return n;}
// Replaces a whole line in the PDF's own font: the leftmost run gets all the text and the other runs are removed.
// Returns like wiz_pdf_settext (1 ok, 2 font lacks glyphs, 3 unsupported, 0 failure).
int wiz_pdf_settext_group(const char* input,const char* output,int pageIndex,const int* idx,int count,int first,const uint16_t* text,double sizeFactor,int setColor,int red,int green,int blue,int alpha,double* box){
 if(!(wiz_pdf_features()&1)||count<1||count>4096)return 3;
 H doc=FPDF_LoadDocument(input,NULL);if(!doc)return 0;H page=FPDF_LoadPage(doc,pageIndex);int ok=0;
 if(page){H o=FPDFPage_GetObject(page,first);H font=o&&FPDFPageObj_GetType(o)==1?FPDFTextObj_GetFont(o):0;H* others=malloc(sizeof(H)*(size_t)count);
  int on=0;if(others)for(int i=0;i<count;i++){if(idx[i]==first)continue;H q=FPDFPage_GetObject(page,idx[i]);if(q)others[on++]=q;}
  if(!font||!others)ok=3;else if(!font_covers(doc,page,pageIndex,font,text))ok=2;
  else if(FPDFText_SetText(o,text)){if(sizeFactor>0&&fabs(sizeFactor-1)>1e-6){Matrix m;if(FPDFPageObj_GetMatrix(o,&m)){m.a*=sizeFactor;m.b*=sizeFactor;m.c*=sizeFactor;m.d*=sizeFactor;FPDFPageObj_SetMatrix(o,&m);}}
   if(setColor)FPDFPageObj_SetFillColor(o,red,green,blue,alpha);
   for(int i=0;i<on;i++)if(FPDFPage_RemoveObject(page,others[i]))FPDFPageObj_Destroy(others[i]);
   float l,bb,r,t;if(box&&FPDFPageObj_GetBounds(o,&l,&bb,&r,&t)){box[0]=l;box[1]=bb;box[2]=r;box[3]=t;}
   ok=save(doc,page,output);}
  if(others)free(others);FPDF_ClosePage(page);}
 FPDF_CloseDocument(doc);return ok;}
// Replaces a whole line with a CoreGraphics patch (local font): all runs are removed and the patch takes the place of
// the first of them in the paint order.
int wiz_pdf_place_group(const char* input,const char* output,int pageIndex,const int* idx,int count,const void* patch,int patchLength,double a,double b,double c,double d,double e,double f){
 if((wiz_pdf_features()&6)!=6||count<1||count>4096)return 3;
 H doc=FPDF_LoadDocument(input,NULL);if(!doc)return 0;H src=FPDF_LoadMemDocument(patch,patchLength,NULL);if(!src){FPDF_CloseDocument(doc);return 0;}
 H page=FPDF_LoadPage(doc,pageIndex);int ok=0;
 if(page){H xobj=FPDF_NewXObjectFromPage(doc,src,0);H form=xobj?FPDF_NewFormObjectFromXObject(xobj):0;H* members=malloc(sizeof(H)*(size_t)count);int insertAt=idx[0];
  for(int i=1;i<count;i++)if(idx[i]<insertAt)insertAt=idx[i];
  int mn=members?handles_for(page,idx,count,members,count):0;Matrix m={(float)a,(float)b,(float)c,(float)d,(float)e,(float)f};
  if(form&&mn==count&&FPDFPageObj_SetMatrix(form,&m)){for(int i=0;i<mn;i++)if(FPDFPage_RemoveObject(page,members[i]))FPDFPageObj_Destroy(members[i]);
   if(!(FPDFPage_InsertObjectAtIndex&&FPDFPage_InsertObjectAtIndex(page,form,(size_t)insertAt)))FPDFPage_InsertObject(page,form);form=0;ok=save(doc,page,output);}
  if(form)FPDFPageObj_Destroy(form);if(xobj)FPDF_CloseXObject(xobj);if(members)free(members);FPDF_ClosePage(page);}
 FPDF_CloseDocument(src);FPDF_CloseDocument(doc);return ok;}
// Moves, scales, rotates or removes a whole line together, around the centre of all its runs.
int wiz_pdf_transform_group(const char* input,const char* output,int pageIndex,const int* idx,int count,double dx,double dy,double scale,double degrees,int remove){
 if(count<1||count>4096)return 0;
 H doc=FPDF_LoadDocument(input,NULL);if(!doc)return 0;H page=FPDF_LoadPage(doc,pageIndex);int ok=0;
 if(page){H* members=malloc(sizeof(H)*(size_t)count);int mn=members?handles_for(page,idx,count,members,count):0;
  if(mn==count){if(remove){for(int i=0;i<mn;i++)if(FPDFPage_RemoveObject(page,members[i]))FPDFPageObj_Destroy(members[i]);ok=save(doc,page,output);}
   else{double box[4]={1e30,1e30,-1e30,-1e30};for(int i=0;i<mn;i++){float l,b,r,t;if(FPDFPageObj_GetBounds(members[i],&l,&b,&r,&t)){if(l<box[0])box[0]=l;if(b<box[1])box[1]=b;if(r>box[2])box[2]=r;if(t>box[3])box[3]=t;}}
    double cx=(box[0]+box[2])/2,cy=(box[1]+box[3])/2,a=scale*cos(degrees*M_PI/180),q=scale*sin(degrees*M_PI/180);
    for(int i=0;i<mn;i++)FPDFPageObj_Transform(members[i],a,q,-q,a,cx+dx-a*cx+q*cy,cy+dy-q*cx-a*cy);ok=save(doc,page,output);}}
  if(members)free(members);FPDF_ClosePage(page);}
 FPDF_CloseDocument(doc);return ok;}

// Moves the children of the top-level form object at `formIndex` onto the page, in the same place (form matrix and
// clip applied) and paint order, then removes the emptied form. Returns the number of children, or -1 when the form
// cannot be opened up (nothing changed). The form's own stream is discarded, so its rewrite does not matter.
static int explode_form(H page,int formIndex){
 H form=FPDFPage_GetObject(page,formIndex);if(!form||FPDFPageObj_GetType(form)!=5||!FPDFFormObj_RemoveObject)return -1;
 int n=form_count(form);if(n<=0)return -1;Matrix fm;if(!FPDFPageObj_GetMatrix(form,&fm))return -1;
 H* kids=malloc(sizeof(H)*(size_t)n);if(!kids)return -1;
 for(int i=0;i<n;i++){kids[i]=FPDFFormObj_GetObject(form,(unsigned long)i);if(!kids[i]){free(kids);return -1;}}
 for(int i=n-1;i>=0;i--)if(!FPDFFormObj_RemoveObject(form,kids[i])){free(kids);return -2;}
 for(int i=0;i<n;i++){H k=kids[i];FPDFPageObj_Transform(k,fm.a,fm.b,fm.c,fm.d,fm.e,fm.f);
  if(FPDFPageObj_TransformClipPath)FPDFPageObj_TransformClipPath(k,fm.a,fm.b,fm.c,fm.d,fm.e,fm.f);
  if(!(FPDFPage_InsertObjectAtIndex&&FPDFPage_InsertObjectAtIndex(page,k,(size_t)(formIndex+1+i))))FPDFPage_InsertObject(page,k);}
 if(FPDFPage_RemoveObject(page,form))FPDFPageObj_Destroy(form);
 free(kids);return n;}
// Opens up the forms that hold the object at path (depth 1-3) so it becomes a top-level page object that can be edited
// like any other. *newIndex receives its top-level index. 1 ok, 3 unsupported, 0 failure (nothing saved).
int wiz_pdf_explode(const char* input,const char* output,int pageIndex,int depth,int i0,int i1,int i2,int i3,int* newIndex){
 if(depth<1||depth>3||!(wiz_pdf_features()&2)||!FPDFFormObj_RemoveObject)return 3;
 H doc=FPDF_LoadDocument(input,NULL);if(!doc)return 0;H page=FPDF_LoadPage(doc,pageIndex);int ok=0;
 if(page){int idx[4]={i0,i1,i2,i3},top=idx[0],good=1;
  for(int d=0;d<depth;d++){if(explode_form(page,top)<0){good=0;break;}top+=idx[d+1];}
  if(good){if(newIndex)*newIndex=top;ok=save(doc,page,output);}
  FPDF_ClosePage(page);}
 FPDF_CloseDocument(doc);return ok;}
