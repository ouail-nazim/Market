// Barcode reading from the camera: the browser's BarcodeDetector when it has one (Android Chrome),
// else the zxing reader bundled with the app; its wasm is served by our own server, never fetched online.
export type Reader = (video: HTMLVideoElement) => Promise<string | null>;

type Detector = { detect: (v: HTMLVideoElement) => Promise<{ rawValue: string }[]> };
type DetectorClass = (new (o: { formats: string[] }) => Detector) & { getSupportedFormats?: () => Promise<string[]> };

// getUserMedia exists only on https or localhost.
export const canScan = !!navigator.mediaDevices?.getUserMedia;

const FORMATS = ["ean_13", "ean_8", "upc_a", "upc_e", "code_128", "code_39"];

async function nativeReader(): Promise<Reader | null> {
  const Barcode = (window as unknown as { BarcodeDetector?: DetectorClass }).BarcodeDetector;
  if (!Barcode) return null;
  const supported = await Barcode.getSupportedFormats?.().catch((): string[] => []);
  if (supported && !supported.includes("ean_13")) return null;
  const detector = new Barcode({ formats: FORMATS });
  return async (video) => (await detector.detect(video).catch(() => []))[0]?.rawValue ?? null;
}

async function zxingReader(): Promise<Reader> {
  const [{ prepareZXingModule, readBarcodes }, { default: wasm }] = await Promise.all([
    import("zxing-wasm/reader"),
    import("zxing-wasm/reader/zxing_reader.wasm?url"),
  ]);
  await prepareZXingModule({ overrides: { locateFile: (path: string, prefix: string) => (path.endsWith(".wasm") ? wasm : prefix + path) }, fireImmediately: true });
  const canvas = document.createElement("canvas");
  const ctx = canvas.getContext("2d", { willReadFrequently: true })!;
  return async (video) => {
    const w = video.videoWidth;
    const h = video.videoHeight;
    if (!w || !h) return null;
    canvas.width = w;
    canvas.height = h;
    ctx.drawImage(video, 0, 0, w, h);
    const found = await readBarcodes(ctx.getImageData(0, 0, w, h), {
      formats: ["EAN-13", "EAN-8", "UPC-A", "UPC-E", "Code128", "Code39"],
      tryHarder: true,
      maxNumberOfSymbols: 1,
    }).catch(() => []);
    return found.find((r) => r.isValid)?.text ?? null;
  };
}

export async function makeReader(): Promise<Reader> {
  return (await nativeReader()) ?? zxingReader();
}
