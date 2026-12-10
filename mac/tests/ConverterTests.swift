import AppKit
import ImageIO

@main struct ConverterTests {
    static func main() throws {
        let root = URL(fileURLWithPath: CommandLine.arguments[1])
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        let input = URL(fileURLWithPath: CommandLine.arguments[2])
        let before = try Data(contentsOf: input)
        for format in ConverterEngine.outputNames {
            let (data, ext) = try ConverterEngine.convert(input, format: format, quality: 0.8, edge: 800)
            let source = CGImageSourceCreateWithData(data as CFData, nil)!
            let image = CGImageSourceCreateImageAtIndex(source, 0, nil)!
            precondition(max(image.width, image.height) == 800)
            let output = try ConverterEngine.save(data, source: input, folder: root, ext: ext)
            let (_, _) = try ConverterEngine.convert(output, format: "PNG", quality: 0.9, edge: 0)
            let again = try ConverterEngine.save(data, source: input, folder: root, ext: ext)
            precondition(again != output)
            print("PASS \(format): encode, decode, resize, collision-safe save")
        }
        let unchanged = try Data(contentsOf: input); precondition(before == unchanged)
        print("PASS original unchanged")
        print("Input types: \(ConverterEngine.readableTypes.count)")
    }
}
