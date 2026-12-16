// Drives src/kokoro.js against the real engine:
//   FOLIVOX_TTS_ENGINE=target/release/folivox-tts gjs -m test-client.js
import GLib from 'gi://GLib'
import { exit } from 'system'
import { KokoroClient } from '../src/kokoro.js'

const loop = new GLib.MainLoop(null, false)
const start = GLib.get_monotonic_time()
const log = x => print(`${((GLib.get_monotonic_time() - start) / 1e6).toFixed(2)}s ${x}`)
const sleep = ms => new Promise(resolve =>
    GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => (resolve(), GLib.SOURCE_REMOVE)))
const ssml = (...sentences) => '<speak xmlns="http://www.w3.org/2001/10/synthesis">'
    + sentences.map((s, i) => `<mark name="${i}"/>${s} `).join('') + '</speak>'
const collect = async (iter, name) => {
    const events = []
    for await (const { mark, message } of iter) {
        events.push(mark ?? message)
        log(`${name}: ${mark ?? message}`)
    }
    return events.join()
}
let failed = false
const check = (name, got, want) => {
    print(`${got === want ? 'PASS' : 'FAIL'} ${name}: ${got}`)
    failed ||= got !== want
}

async function main() {
    const client = new KokoroClient()
    check('marks in order, then END',
        await collect(await client.speak(ssml('The first sentence.', 'Then the second one.', '* * *', 'Last.')), 'a'),
        '0,1,2,3,END')

    const b = collect(await client.speak(ssml('This sentence is long enough to be stopped in the middle of it.', 'Never heard.')), 'b')
    await sleep(1500)
    await client.stop()
    check('stop gives STOPPED', await b, '0,STOPPED')

    client.speed = 2
    check('next speak has no stray events',
        await collect(await client.speak(ssml('After the stop.')), 'c'), '0,END')

    const d = collect(await client.speak(ssml('This one is replaced at once.')), 'd')
    const e = collect(await client.speak(ssml('By this one.')), 'e')
    check('replaced speak', await d, 'STOPPED')
    check('replacing speak', await e, '0,END')

    client.voice = 'piper:it_IT-paola-medium'
    check('other voice and engine',
        await collect(await client.speak(ssml('Buongiorno a tutti.')), 'p'), '0,END')

    client.voice = 'kokoro:none'
    try {
        await collect(await client.speak(ssml('No.')), 'n')
        check('missing voice is an error', 'no error', 'error')
    } catch (err) {
        log(err.message)
        check('missing voice is an error', 'error', 'error')
    }
    client.voice = 'kokoro:af_heart'

    check('empty text ends', await collect(await client.speak('<speak/>'), 'f'), 'END')

    try {
        await collect(await client.speak('<broken'), 'g')
        check('bad SSML is an error', 'no error', 'error')
    } catch (err) {
        log(err.message)
        check('bad SSML is an error', 'error', 'error')
    }
}

main().catch(e => (failed = true, console.error(e))).finally(() => loop.quit())
loop.run()
exit(failed ? 1 : 0)
