import SwiftUI
import PDFKit
import AppKit

@main struct WorkspaceReview {
 @MainActor static func main() async throws {
  _ = NSApplication.shared
  if CommandLine.arguments.count == 3 && CommandLine.arguments[1] == "--recover-check" {
      let recovered = PDFWorkspaceModel(recoveryURL: URL(fileURLWithPath: CommandLine.arguments[2]))
      precondition(recovered.count == 5 && recovered.groupRanges == "1-2, 3-5" && recovered.groupedSplit)
      precondition(recovered.document.page(at: 0)?.rotation == 90)
      print("PASS recovery in a fresh process"); return
  }
  NSImage(contentsOfFile: "/Users/adzim/Documents/Codex/2026-10-21/de/work/WizLab.app/Contents/Resources/StudioIcon.png")?.setName("StudioIcon")
  let root = URL(fileURLWithPath: "/Users/adzim/Documents/Codex/2026-10-21/de/work/pdf-workspace-tests")
  try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
  func fixture(_ title: String, pages: Int) throws -> URL {
   let data = NSMutableData(); let consumer = CGDataConsumer(data: data)!
   var box = CGRect(x: 0, y: 0, width: 420, height: 560)
   let context = CGContext(consumer: consumer, mediaBox: &box, nil)!
   for i in 1...pages {
    context.beginPDFPage(nil); NSGraphicsContext.saveGraphicsState(); NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
    NSColor.white.setFill(); box.fill()
    ("\(title) — Page \(i)" as NSString).draw(at: CGPoint(x: 40, y: 470), withAttributes: [.font:NSFont.systemFont(ofSize: 24), .foregroundColor:NSColor.black])
    ("WizLab PDF workspace\nRead, arrange and export your documents." as NSString).draw(in: CGRect(x:40,y:300,width:340,height:120), withAttributes:[.font:NSFont.systemFont(ofSize:16),.foregroundColor:NSColor.darkGray])
    NSGraphicsContext.restoreGraphicsState(); context.endPDFPage()
   }
   context.closePDF(); let url=root.appendingPathComponent(title+".pdf"); try (data as Data).write(to:url); return url
  }
  let a=try fixture("Project brief", pages:3), b=try fixture("Appendix",pages:2)
  let original=try Data(contentsOf:a)

  let contentDoc=PDFDocument(data:original)!
  let hit=contentDoc.findString("Project brief",withOptions:[]).first!
  let hitBox=hit.bounds(for:contentDoc.page(at:0)!)
  guard let picked=try PDFNativeEngine.pick(contentDoc,page:0,point:CGPoint(x:hitBox.midX,y:hitBox.midY)) else {fatalError("Original text could not be picked")}
  let clickModel=PDFWorkspaceModel();clickModel.add([a])
  let clickState=PDFEditState();precondition(clickState.tool == .original)
  let clickView=WizPDFEditView(frame:NSRect(x:0,y:0,width:700,height:700))
  let clickWindow=NSWindow(contentRect:clickView.frame,styleMask:[.titled],backing:.buffered,defer:false)
  clickWindow.contentView=clickView;clickView.document=clickModel.document;clickView.model=clickModel;clickView.editing=clickState;clickView.editingEnabled=true;clickView.autoScales=true
  clickView.layoutDocumentView()
  let clickPage=clickModel.document.page(at:0)!
  let viewPoint=clickView.convert(CGPoint(x:hitBox.midX,y:hitBox.midY),from:clickPage)
  let windowPoint=clickView.convert(viewPoint,to:nil)
  let event=NSEvent.mouseEvent(with:.leftMouseDown,location:windowPoint,modifierFlags:[],timestamp:0,windowNumber:clickWindow.windowNumber,context:nil,eventNumber:1,clickCount:1,pressure:1)!
  clickView.mouseDown(with:event)
  precondition(clickState.original != nil && !clickState.text.isEmpty,"Default Edit click must select original text")
  print("PASS default Edit mode and native mouse selection of original text")
  let edit=PDFEditState();edit.text="WizLab Edited";edit.size=24
  let edited=try PDFNativeEngine.replaceText(contentDoc,object:picked,state:edit)
  precondition(edited.page(at:0)!.string!.contains("WizLab Edited"))
  let editedImage=edited.page(at:0)!.thumbnail(of:NSSize(width:420,height:560),for:.mediaBox)
  let editedBitmap=NSBitmapImageRep(data:editedImage.tiffRepresentation!)!
  let background=editedBitmap.colorAt(x:5,y:5)!.usingColorSpace(.deviceRGB)!
  precondition(background.redComponent>0.95 && background.greenComponent>0.95 && background.blueComponent>0.95,"Background color changed after content edit")
  precondition(!edited.page(at:0)!.string!.contains(picked.text))
  let preservedOriginal = try Data(contentsOf:a);precondition(preservedOriginal == original)
  let shifted=try PDFNativeEngine.transform(contentDoc,object:picked,x:25,y:12,scale:1,degrees:0)
  let shiftedHit=try PDFNativeEngine.pick(shifted,page:0,point:CGPoint(x:hitBox.midX+25,y:hitBox.midY+12))
  precondition(shiftedHit != nil)
  let erased=try PDFNativeEngine.transform(contentDoc,object:picked,x:0,y:0,scale:1,degrees:0,remove:true)
  precondition(!erased.page(at:0)!.string!.contains(picked.text))
  var watermark=PDFICStamp();watermark.purpose="UNTUK UJIAN SAHAJA";watermark.recipient="Adzim"
  let stamped=try PDFEditEngine.stamp(contentDoc,indices:[0],settings:watermark)
  precondition(stamped.pageCount==3 && stamped.page(at:0)!.string!.contains("UNTUK UJIAN SAHAJA"))
  precondition(stamped.page(at:1)!.string==contentDoc.page(at:1)!.string)
  watermark.flatten=true
  let flat=try PDFEditEngine.stamp(contentDoc,indices:[0],settings:watermark)
  precondition((flat.page(at:0)!.string ?? "").isEmpty)
  precondition(abs(flat.page(at:0)!.bounds(for:.mediaBox).width-420)<1)
  let redacted=try PDFEditEngine.redact(contentDoc,areas:[(0,hitBox)])
  precondition(redacted.pageCount==3 && (redacted.string ?? "").trimmingCharacters(in:.whitespacesAndNewlines).isEmpty)
  precondition(redacted.page(at:0)!.annotations.isEmpty)
  let annotation=PDFAnnotation(bounds:CGRect(x:30,y:200,width:200,height:40),forType:.freeText,withProperties:nil)
  edit.text="Editable annotation";edit.style(annotation);annotation.userName="WizLab";contentDoc.page(at:0)!.addAnnotation(annotation)
  let annotationReload=PDFDocument(data:try PDFToolsEngine.data(contentDoc))!
  precondition(annotationReload.page(at:0)!.annotations.contains{$0.contents=="Editable annotation"})
  let imageContext=CGContext(data:nil,width:100,height:60,bitsPerComponent:8,bytesPerRow:400,space:CGColorSpaceCreateDeviceRGB(),bitmapInfo:CGImageAlphaInfo.premultipliedLast.rawValue)!
  imageContext.setFillColor(NSColor.red.cgColor);imageContext.fill(CGRect(x:0,y:0,width:100,height:60))
  let withImage=try PDFNativeEngine.insertImage(contentDoc,page:0,image:imageContext.makeImage()!)
  let imageObject=try PDFNativeEngine.pick(withImage,page:0,point:CGPoint(x:100,y:100))
  precondition(imageObject?.image == true)
  let recognized=try await Task.detached {let doc=PDFDocument(data:original)!;return try withExtendedLifetime(doc){try PDFEditEngine.recognize(doc.page(at:0)!)}}.value
  precondition(recognized.localizedCaseInsensitiveContains("Project"))
  try PDFToolsEngine.data(edited).write(to:root.appendingPathComponent("edited-original.pdf"))
  try PDFToolsEngine.data(stamped).write(to:root.appendingPathComponent("palang-preview.pdf"))
  try PDFToolsEngine.data(redacted).write(to:root.appendingPathComponent("redacted.pdf"))
  print("PASS original text replacement/removal, move, image insertion, annotation roundtrip, Palang IC, flatten, redaction and OCR")
  let state=UtilityState(), m=state.pdfWorkspace
  m.add([a,b]); print("Imported",m.count,m.error ?? "ok"); precondition(m.count==5 && m.error==nil)
  m.undo(); precondition(m.count==0); m.redo(); precondition(m.count==5)
  let first=m.document.page(at:0)!.string!
  m.move(0,before:5); precondition(m.document.page(at:4)!.string==first)
  m.undo(); precondition(m.document.page(at:0)!.string==first)
  m.redo(); precondition(m.document.page(at:4)!.string==first)
  m.selection=[1,3]; m.rotate(); precondition(m.document.page(at:1)!.rotation==90)
  m.delete(); precondition(m.count==3); m.undo(); precondition(m.count==5)
  let parsed = try PDFWorkspaceModel.parseRange("1-3, 5",count:5); precondition(parsed==[0,1,2,4])
  do { _=try PDFWorkspaceModel.parseRange("0, 7",count:5); fatalError("Invalid range accepted") } catch {}
  let history=HistoryStore(fileURL:root.appendingPathComponent("history.json"))
  let policy=OutputPolicy(folder:root.appendingPathComponent("exports"),suffix:"_test",replace:false)
  func wait() async throws { for _ in 0..<6000 { if !m.busy {return}; try await Task.sleep(for:.milliseconds(10)) }; fatalError("Timed out") }
  m.action = .split; m.selection=[0,2]; m.export(policy:policy,history:history); try await wait()
  precondition(m.outputs.count==2 && m.error==nil)
  for url in m.outputs {precondition(PDFDocument(url:url)?.pageCount==1)}
  let previous=m.outputs
  m.export(policy:policy,history:history); try await wait(); precondition(Set(previous).isDisjoint(with:m.outputs))
  m.action = .toImages; m.format="PNG"; m.selection=[0]; m.export(policy:policy,history:history); try await wait()
  precondition(m.outputs.count==1 && NSImage(contentsOf:m.outputs[0]) != nil)
  m.compress(); try await wait(); precondition(m.compressed != nil && PDFDocument(data:m.compressed!)?.pageCount==5)
  let preserved = try Data(contentsOf:a); precondition(preserved==original)
  precondition(m.document.findString("WizLab",withOptions:[]).count==5)
  precondition(ToolCatalog.image.contains{$0.id=="splitter"})
  let splitter=Model(); let image=NSImage(size:NSSize(width:600,height:200)); image.lockFocus(); NSColor.blue.setFill(); NSRect(x:0,y:0,width:600,height:200).fill(); image.unlockFocus()
  let imageURL=root.appendingPathComponent("wide.png"); let bitmap=NSBitmapImageRep(data:image.tiffRepresentation!)!; try bitmap.representation(using:.png,properties:[:])!.write(to:imageURL)
  splitter.load(imageURL); splitter.count=3; splitter.destination=root; splitter.export()
  while splitter.busy {try await Task.sleep(for:.milliseconds(20))}
  precondition(splitter.exported != nil && splitter.error==nil)
  let tiles = try FileManager.default.contentsOfDirectory(at:splitter.exported!,includingPropertiesForKeys:nil); precondition(tiles.count==3)
  print("PASS merge, reorder, undo/redo, rotation, deletion, ranges, split, conversion, compression, search, original preservation, output collisions and Image Splitter export")
  m.action = .split; m.groupedSplit = true; m.groupRanges = "1-2, 3-5"; m.groupNames = "Part\nPart"
  let replacing = OutputPolicy(folder: policy.folder, suffix: "_group", replace: true)
  m.export(policy: replacing, history: history); try await wait()
  precondition(m.outputs.count == 2 && m.outputs[0] != m.outputs[1] && m.error == nil)
  precondition(PDFDocument(url: m.outputs[0])?.pageCount == 2 && PDFDocument(url: m.outputs[1])?.pageCount == 3)
  precondition(PDFDocument(url: m.outputs[1])?.page(at: 0)?.string == m.document.page(at: 2)?.string)
  let groups = try PDFWorkspaceModel.splitGroups("1–2, 3–5", count: 5); precondition(groups == [[0,1],[2,3,4]])
  for invalid in ["", "1-2,", "4-2", "1-6", "0-2"] { do { _ = try PDFWorkspaceModel.splitGroups(invalid, count: 5); fatalError("Invalid group accepted") } catch {} }
  let recovery = root.appendingPathComponent(UUID().uuidString).appendingPathComponent("session.json")
  let saved = PDFWorkspaceModel(recoveryURL: recovery)
  saved.add([a,b]); saved.selection = [0]; saved.rotate(); saved.action = .split
  saved.groupedSplit = true; saved.groupRanges = "1-2, 3-5"; saved.groupNames = "Intro\nDetails"
  try await Task.sleep(for: .milliseconds(800))
  precondition(FileManager.default.fileExists(atPath: recovery.path), "Debounced autosave did not run")
  let child = Process(); child.executableURL = URL(fileURLWithPath: CommandLine.arguments[0]); child.arguments = ["--recover-check", recovery.path]; try child.run(); child.waitUntilExit(); precondition(child.terminationStatus == 0)
  saved.range = "1-5"; saved.flushRecovery()
  try Data("interrupted file".utf8).write(to: recovery)
  let fallback = PDFWorkspaceModel(recoveryURL: recovery); precondition(fallback.count == 5 && fallback.groupNames == "Intro\nDetails")
  fallback.clear(); let empty = PDFWorkspaceModel(recoveryURL: recovery); precondition(empty.count == 0)
  let backup = try PDFRecoveryStore.read(recovery.appendingPathExtension("previous")); precondition(backup.pdf.isEmpty, "Discarded workspace could return from backup")
  let corrupt = root.appendingPathComponent(UUID().uuidString + ".json"); let damaged = Data("unreadable recovery".utf8); try damaged.write(to: corrupt)
  let unreadable = PDFWorkspaceModel(recoveryURL: corrupt); unreadable.flushRecovery()
  let untouched = try Data(contentsOf: corrupt); precondition(untouched == damaged, "Unreadable recovery was overwritten without edits")
  let blocked = root.appendingPathComponent("not-a-directory"); try Data().write(to: blocked)
  let failure = PDFWorkspaceModel(recoveryURL: blocked.appendingPathComponent("session.json")); failure.add([a]); failure.flushRecovery(); precondition(failure.recoveryStatus.contains("failed") && failure.count == 3)
  let sync = PDFCompareState(), before = PDFView(frame: NSRect(x: 0, y: 0, width: 400, height: 500)), after = PDFView(frame: NSRect(x: 0, y: 0, width: 400, height: 500))
  before.document = m.document; after.document = PDFDocument(data: try PDFToolsEngine.data(m.document))
  sync.before = before; sync.after = after; before.scaleFactor = 1; after.scaleFactor = 1
  sync.zoom(1.25); precondition(abs(before.scaleFactor - after.scaleFactor) < 0.001 && abs(before.scaleFactor - 1.25) < 0.01)
  sync.go(to: 2); precondition(before.document?.index(for: before.currentPage!) == after.document?.index(for: after.currentPage!))
  let linked = PDFCompareState()
  let comparisonHost = NSHostingView(rootView: PDFComparisonCanvas(original: m.document, compressed: PDFDocument(data: try PDFToolsEngine.data(m.document))!, sync: linked).frame(width: 900, height: 500))
  let comparisonWindow = NSWindow(contentRect: NSRect(x:0,y:0,width:900,height:500), styleMask:.borderless, backing:.buffered, defer:false)
  comparisonWindow.isReleasedWhenClosed = false; comparisonWindow.contentView = comparisonHost; comparisonHost.layoutSubtreeIfNeeded()
  try await Task.sleep(for:.milliseconds(200))
  linked.before!.autoScales = false; linked.before!.scaleFactor = 1.4
  try await Task.sleep(for:.milliseconds(100))
  precondition(abs(linked.after!.scaleFactor - 1.4) < 0.01, "Viewer zoom notification did not sync")
  linked.before!.go(to: linked.before!.document!.page(at:3)!)
  try await Task.sleep(for:.milliseconds(100))
  precondition(linked.before!.document!.index(for: linked.before!.currentPage!) == linked.after!.document!.index(for: linked.after!.currentPage!), "Viewer page notification did not sync")
  comparisonWindow.contentView = nil
  m.screen.toggle(); precondition(m.previewDocument == nil && m.compressed == nil, "Stale compression preview kept after quality change")
  m.compress(); try await wait()
  state.selected = "pdf"; precondition(state.sidebarCollapsed); state.pdfFocus = true; state.selected = "image"; precondition(!state.pdfFocus)
  print("PASS grouped exports, names/collisions, malformed ranges, autosave, fresh-process recovery, fallback, clear, write failure, synchronized zoom/page and Focus navigation")
  let prefs=AppPreferences(); prefs.outputFolder=root
  let gif=VideoGIFModel(), download=DownloadModel(), raw=RawModel(), enhance=EnhanceModel(), compressors=CompressorStore()
  state.selected="pdf"; m.action = .merge; m.showCompressed=false; m.selection=[0]
  for (name, dark, grid) in [("reader-light",false,false),("organize-dark",true,true),("compare-focus",false,false),("image-tools",false,false)] {
   prefs.appearance=dark ? "Dark":"Light"; m.organize=grid; state.selected=name=="image-tools" ? "image":"pdf"
   state.pdfFocus = name == "compare-focus"
   if name == "compare-focus" { m.action = .compress; m.showCompressed = true } else { m.action = .merge }
   let view=UtilityView().environmentObject(state).environmentObject(prefs).environmentObject(history).environmentObject(gif).environmentObject(splitter).environmentObject(download).environmentObject(raw).environmentObject(enhance).environmentObject(compressors).frame(width:1400,height:880)
   let hosting=NSHostingView(rootView:view); let window=NSWindow(contentRect:NSRect(x:0,y:0,width:1400,height:880),styleMask:.borderless,backing:.buffered,defer:false);window.isReleasedWhenClosed=false;window.contentView=hosting;window.appearance=NSAppearance(named:dark ? .darkAqua:.aqua)
   hosting.layoutSubtreeIfNeeded();try await Task.sleep(for:.milliseconds(200));hosting.layoutSubtreeIfNeeded()
   let rep=hosting.bitmapImageRepForCachingDisplay(in:hosting.bounds)!;hosting.cacheDisplay(in:hosting.bounds,to:rep);try rep.representation(using:.png,properties:[:])!.write(to:root.appendingPathComponent(name+".png"));window.contentView=nil
  }
  print("PASS Light/Dark native workspace renders")
 }
}
