import JSZip from 'jszip';
import fs from 'fs';

async function test() {
    const zip = new JSZip();
    zip.file("test.txt", "Hello world");
    const content = await zip.generateAsync({ type: 'nodebuffer' });
    fs.writeFileSync("test.zip", content);
    console.log("Done");
}
test();
