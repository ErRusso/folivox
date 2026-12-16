// What the read-aloud player needs from the book, inside the web view.
import { TTS } from '../foliate-js/tts.js'
import { textWalker } from '../foliate-js/text-walker.js'

const SKIP = 'rt, rp, script, style'

// Ruby text (the reading printed above Japanese or Chinese words) would be
// spoken a second time, so it is left out of both the marks and the speech.
const walkerWithoutRuby = function* (x, func) {
    if (x.nodeType === 11) for (const el of x.querySelectorAll(SKIP)) el.remove()
    yield* textWalker(x, func, node => {
        if (node.nodeType !== 1) return NodeFilter.FILTER_ACCEPT
        return node.matches(SKIP)
            ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_SKIP
    })
}

export const setupNarration = view => {
    // One mark per sentence: the voice engine works sentence by sentence.
    view.initTTS = async () => {
        const { doc } = view.renderer.getContents()[0]
        if (view.tts?.doc === doc) return
        view.tts = new TTS(doc, walkerWithoutRuby,
            range => view.renderer.scrollToAnchor(range, true), 'sentence')
        view.tts.unused = true
    }
}

// Starts at the first sentence of the page on screen.
export const fromPage = view => {
    const { tts, lastLocation } = view
    tts.unused = false
    const range = lastLocation?.range
    if (range?.startContainer.ownerDocument === tts.doc) try {
        return tts.from(range)
    } catch (e) {
        console.warn(e)
    }
    return tts.start()
}

// Both return false at the end (or start) of the book.
const changeSection = async (view, method) => {
    const before = view.renderer.getContents()[0].index
    await view.renderer[method]()
    return view.renderer.getContents()[0].index !== before
}
export const nextSection = view => changeSection(view, 'nextSection')

// The paragraph before this one. From the first paragraph of a chapter, that
// is the last one of the chapter before. (`tts.prev` gives nothing there, and
// the player would take that for the end of the chapter and move forward.)
export const previousBlock = async (view, paused) => {
    view.tts.unused = false
    const ssml = view.tts.prev(paused)
    if (ssml) return ssml
    while (await changeSection(view, 'prevSection')) {
        await view.initTTS()
        view.tts.unused = false
        let found = false
        while (view.tts.next(paused)) found = true
        // Sections without text, such as a cover, are passed over.
        if (found) return view.tts.resume()
    }
    return view.tts.start()
}

export const nextBlock = async (view, paused) => {
    view.tts.unused = false
    const ssml = view.tts.next(paused)
    // While playing, the player itself moves to the next chapter.
    if (ssml || !paused) return ssml
    while (await nextSection(view)) {
        await view.initTTS()
        view.tts.unused = false
        const first = view.tts.next(true)
        if (first) return first
    }
}
