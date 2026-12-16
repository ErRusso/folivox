import Gio from 'gi://Gio'
import GLib from 'gi://GLib'

// Talks to the `folivox-tts` voice engine (see ../tts-engine).

const program = () => GLib.getenv('FOLIVOX_TTS_ENGINE')
    ?? (pkg.bindir ? GLib.build_filenamev([pkg.bindir, 'folivox-tts']) : 'folivox-tts')

const spawn = args => Gio.Subprocess.new([program(), ...args],
    Gio.SubprocessFlags.STDIN_PIPE | Gio.SubprocessFlags.STDOUT_PIPE)

const lines = process => {
    const stream = Gio.DataInputStream.new(process.get_stdout_pipe())
    return () => new Promise((resolve, reject) =>
        stream.read_line_async(GLib.PRIORITY_DEFAULT, null, (_, res) => {
            try {
                resolve(stream.read_line_finish_utf8(res)[0])
            } catch (e) {
                reject(e)
            }
        }))
}

// Runs one engine command that reports progress: a download.
// Returns { done: Promise, cancel() }.
const task = (args, onProgress) => {
    const process = spawn(args)
    const read = lines(process)
    let cancelled = false
    const done = (async () => {
        for (let line = await read(); line !== null; line = await read()) {
            const event = JSON.parse(line)
            if (event.event === 'progress') onProgress?.(event.done / event.total)
            else if (event.event === 'end') return true
            else if (event.event === 'error') {
                if (cancelled) return false
                throw new Error(event.message)
            }
        }
        if (cancelled) return false
        throw new Error('The voice engine stopped')
    })()
    return {
        done,
        cancel: () => {
            cancelled = true
            process.force_exit()
        },
    }
}

export const catalog = async () => {
    const process = spawn(['catalog'])
    const line = await lines(process)()
    if (line === null) throw new Error('The voice engine stopped')
    return JSON.parse(line)
}

export const install = (voice, onProgress) => task(['install', voice], onProgress)

export class KokoroClient {
    voice = 'kokoro:af_heart'
    speed = 1
    #process
    #stdin
    #id = 0
    #current // the utterance that plays now: { id, push }

    #spawn() {
        if (this.#process) return
        const process = spawn([])
        this.#process = process
        this.#stdin = process.get_stdin_pipe()
        this.#receive(lines(process), process)
    }
    async #receive(read, process) {
        try {
            for (let line = await read(); line !== null; line = await read()) {
                const { event, id, mark, message } = JSON.parse(line)
                if (id !== this.#current?.id) continue
                if (event === 'mark') this.#current.push({ mark })
                else if (event === 'end') this.#current.push({ message: 'END' })
                else if (event === 'error')
                    this.#current.push({ error: new Error(message) })
            }
        } catch (e) {
            console.error(e)
        }
        if (this.#process !== process) return
        this.#process = null
        this.#current?.push({ error: new Error('The voice engine stopped') })
    }
    #send(command) {
        this.#spawn()
        const bytes = new TextEncoder().encode(JSON.stringify(command) + '\n')
        this.#stdin.write_all(bytes, null)
        this.#stdin.flush(null)
    }
    #utterance(id) {
        const queue = []
        let wake, done = false
        const push = value => {
            queue.push(value)
            wake?.()
        }
        const next = async () => {
            if (done) return { done }
            while (!queue.length) await new Promise(resolve => wake = resolve)
            const value = queue.shift()
            done = !value.mark
            if (value.error) throw value.error
            return { value, done: false }
        }
        return { id, push, iter: { [Symbol.asyncIterator]: () => ({ next }) } }
    }
    // Resolves to an async iterable of { mark }, then { message: 'END' | 'STOPPED' }.
    async speak(ssml) {
        this.#current?.push({ message: 'STOPPED' })
        const utterance = this.#utterance(++this.#id)
        this.#current = utterance
        this.#send({ cmd: 'speak', id: utterance.id, ssml: ssml ?? '<speak/>',
            voice: this.voice, speed: this.speed })
        return utterance.iter
    }
    async stop() {
        this.#current?.push({ message: 'STOPPED' })
        this.#current = null
        if (this.#process) this.#send({ cmd: 'stop' })
    }
}
