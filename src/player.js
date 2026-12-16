import Gtk from 'gi://Gtk'
import GLib from 'gi://GLib'
import GObject from 'gi://GObject'
import { gettext as _ } from 'gettext'

import * as utils from './utils.js'
import { KokoroClient, catalog, install } from './kokoro.js'

let storage
const settings = () => storage ??= new utils.JSONStorage(pkg.configdir, 'player', 2)

let voiceList
const voices = () => voiceList ??= catalog().catch(e => {
    voiceList = null
    throw e
})

const baseLanguage = code => (code ?? '').split(/[-_]/)[0].toLowerCase()

// The voice to use for a book when the reader has not chosen one.
const pickVoice = (list, language) => {
    const lang = baseLanguage(language) || 'en'
    const saved = settings().get('voices', {})[lang]
    const found = list.find(voice => voice.id === saved)
    if (found) return found
    const region = (language ?? '').replace('_', '-').toLowerCase()
    const score = voice => (baseLanguage(voice.lang) === lang ? 16 : 0)
        + (voice.id.startsWith('kokoro:') ? 4 : 0)
        + (voice.lang.toLowerCase() === region ? 2 : 0)
        + (voice.installed ? 8 : 0)
        + (voice.id === 'kokoro:af_heart' ? 1 : 0)
    return [...list].sort((a, b) => score(b) - score(a))[0]
}

const ENGINES = { kokoro: 'Kokoro', piper: 'Piper' }
const engineOf = voice => voice.id.split(':')[0]

// Installed if possible, else a voice of medium quality: a fair size and sound.
const firstChoice = voices => voices.find(v => v.installed)
    ?? voices.find(v => v.label.includes('(medium)')) ?? voices[0]

const voiceLabel = voice => voice.label
    + (voice.installed ? '' : ` · ${GLib.format_size(voice.size)}`)

const button = (icon, tooltip, onClick) => utils.connect(new Gtk.Button({
    icon_name: icon, tooltip_text: tooltip, css_classes: ['flat'],
    valign: Gtk.Align.CENTER,
}), { 'clicked': onClick })

// The player bar. It emits the signals that book-viewer.js answers with SSML.
export const Player = GObject.registerClass({
    GTypeName: 'FoliatePlayer',
    Signals: {
        'init': { return_type: GObject.TYPE_JSOBJECT },
        'start': { return_type: GObject.TYPE_JSOBJECT },
        'resume': { return_type: GObject.TYPE_JSOBJECT },
        'backward': { return_type: GObject.TYPE_JSOBJECT },
        'forward': { return_type: GObject.TYPE_JSOBJECT },
        'backward-paused': { return_type: GObject.TYPE_JSOBJECT },
        'forward-paused': { return_type: GObject.TYPE_JSOBJECT },
        'highlight': {
            param_types: [GObject.TYPE_STRING],
            return_type: GObject.TYPE_JSOBJECT,
        },
        'next-section': { return_type: GObject.TYPE_JSOBJECT },
    },
}, class extends Gtk.Box {
    #client = new KokoroClient()
    #state = 'stopped'
    #language = ''
    #voice
    #list = []
    #task // a running download
    #turn = 0 // goes up with every command, so late answers are dropped
    #moves = Promise.resolve()
    #updating = false

    constructor(params) {
        super(params)
        this.orientation = Gtk.Orientation.VERTICAL
        this.add_css_class('toolbar')

        const row = new Gtk.Box({ spacing: 6, halign: Gtk.Align.CENTER, hexpand: true })
        this.backButton = button('media-skip-backward-symbolic', _('Previous Paragraph'), () => this.backward())
        this.playButton = button('media-playback-start-symbolic', _('Read Aloud'), () => this.toggle())
        this.playButton.css_classes = ['circular', 'suggested-action']
        this.stopButton = button('media-playback-stop-symbolic', _('Stop'), () => this.stop())
        this.forwardButton = button('media-skip-forward-symbolic', _('Next Paragraph'), () => this.forward())
        utils.setDirection(row, Gtk.TextDirection.LTR)
        for (const w of [this.backButton, this.playButton, this.stopButton, this.forwardButton])
            row.append(w)
        this.voiceButton = new Gtk.MenuButton({
            popover: this.#makeSettings(), direction: Gtk.ArrowType.UP,
            always_show_arrow: true, css_classes: ['flat'],
            tooltip_text: _('Language, Voice and Speed'),
        })
        this.voiceButton.label = _('Voice')
        row.append(this.voiceButton)
        this.append(row)

        this.status = new Gtk.Box({ spacing: 6, visible: false, margin_start: 12, margin_end: 12 })
        this.statusLabel = new Gtk.Label({ css_classes: ['caption'], ellipsize: 3 })
        this.progress = new Gtk.ProgressBar({ hexpand: true, valign: Gtk.Align.CENTER })
        this.status.append(this.statusLabel)
        this.status.append(this.progress)
        this.status.append(button('window-close-symbolic', _('Cancel'), () => this.cancel()))
        this.append(this.status)
    }

    #makeSettings() {
        const grid = new Gtk.Grid({ row_spacing: 9, column_spacing: 12,
            margin_top: 6, margin_bottom: 6, margin_start: 6, margin_end: 6 })
        const label = (text, row) => grid.attach(
            new Gtk.Label({ label: text, xalign: 0 }), 0, row, 1, 1)

        this.languages = new Gtk.DropDown({ enable_search: true, hexpand: true,
            expression: Gtk.PropertyExpression.new(Gtk.StringObject, null, 'string') })
        this.voiceNames = new Gtk.DropDown({ hexpand: true })
        this.speedScale = new Gtk.Scale({ hexpand: true, width_request: 220,
            draw_value: true, digits: 2, round_digits: 2,
            adjustment: new Gtk.Adjustment({ lower: 0.5, upper: 2, step_increment: 0.05,
                page_increment: 0.25, value: settings().get('speed', 1) }) })
        this.speedScale.set_format_value_func((_, value) => `${value.toFixed(2)}×`)
        this.speedScale.add_mark(1, Gtk.PositionType.BOTTOM, null)
        this.#client.speed = this.speedScale.get_value()

        label(_('Language'), 0)
        grid.attach(this.languages, 1, 0, 1, 1)
        this.models = new Gtk.DropDown({ hexpand: true })
        this.modelLabel = new Gtk.Label({ label: _('Model'), xalign: 0 })
        grid.attach(this.modelLabel, 0, 1, 1, 1)
        grid.attach(this.models, 1, 1, 1, 1)
        label(_('Voice'), 2)
        grid.attach(this.voiceNames, 1, 2, 1, 1)
        label(_('Speed'), 3)
        grid.attach(this.speedScale, 1, 3, 1, 1)
        this.languages.connect('notify::selected', () => this.#chooseLanguage())
        this.models.connect('notify::selected', () => this.#chooseModel())
        this.voiceNames.connect('notify::selected', () => this.#chooseVoice())
        // Wait until the slider rests, or each step would restart the sentence.
        let timeout
        this.speedScale.connect('value-changed', () => {
            if (timeout) GLib.source_remove(timeout)
            timeout = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 400, () => {
                timeout = 0
                this.#client.speed = this.speedScale.get_value()
                settings().set('speed', this.#client.speed)
                this.#restart()
                return GLib.SOURCE_REMOVE
            })
        })
        const popover = new Gtk.Popover({ child: grid })
        return popover
    }

    // Called for each opened book.
    async load(language) {
        this.#language = language
        try {
            this.#list = await voices()
            this.#setVoice(pickVoice(this.#list, language))
            this.#fill()
        } catch (e) {
            this.#error(e)
        }
    }
    #fill() {
        this.#updating = true
        const names = [...new Set(this.#list.map(v => v.language))].sort()
        this.languageNames = names
        this.languages.model = Gtk.StringList.new(names)
        this.languages.selected = names.indexOf(this.#voice.language)
        this.#fillVoices()
        this.#updating = false
    }
    #fillVoices() {
        const updating = this.#updating
        this.#updating = true
        const inLanguage = this.#list.filter(v => v.language === this.#voice.language)
        const engines = [...new Set(inLanguage.map(engineOf))].sort()
        // Only when it changes: replacing the list of a drop-down while it
        // reports a selection freezes GTK.
        if (engines.join() !== this.engines?.join())
            this.models.model = Gtk.StringList.new(engines.map(e => ENGINES[e]))
        this.engines = engines
        this.models.selected = this.engines.indexOf(engineOf(this.#voice))
        this.models.visible = this.modelLabel.visible = this.engines.length > 1
        this.choices = inLanguage.filter(v => engineOf(v) === engineOf(this.#voice))
        this.voiceNames.model = Gtk.StringList.new(this.choices.map(voiceLabel))
        this.voiceNames.selected = this.choices.findIndex(v => v.id === this.#voice.id)
        this.#updating = updating
    }
    #chooseLanguage() {
        if (this.#updating) return
        const language = this.languageNames[this.languages.selected]
        const choices = this.#list.filter(v => v.language === language)
        const saved = settings().get('voices', {})[baseLanguage(choices[0].lang)]
        this.#setVoice(choices.find(v => v.id === saved) ?? firstChoice(choices))
        this.#fillVoices()
        this.#restart()
    }
    #chooseModel() {
        if (this.#updating) return
        const engine = this.engines[this.models.selected]
        const choices = this.#list.filter(v =>
            v.language === this.#voice.language && engineOf(v) === engine)
        if (!choices.length) return
        this.#remember(firstChoice(choices))
        this.#fillVoices()
        this.#restart()
    }
    #chooseVoice() {
        if (this.#updating) return
        const voice = this.choices[this.voiceNames.selected]
        if (!voice) return
        this.#remember(voice)
        this.#restart()
    }
    // Remembered for books in the language of this one.
    #remember(voice) {
        this.#setVoice(voice)
        const saved = settings().get('voices', {})
        const key = baseLanguage(this.#language) || baseLanguage(voice.lang)
        settings().set('voices', { ...saved, [key]: voice.id })
    }
    #setVoice(voice) {
        this.#voice = voice
        this.#client.voice = voice.id
        this.voiceButton.label = voice.label.replace(/ \(.*\)$/, '')
    }

    get state() {
        return this.#state
    }
    #setState(state) {
        this.#state = state
        const busy = state === 'playing' || state === 'preparing'
        this.playButton.icon_name = busy
            ? 'media-playback-pause-symbolic' : 'media-playback-start-symbolic'
        this.playButton.tooltip_text = busy ? _('Pause') : _('Read Aloud')
    }
    #status(text, fraction) {
        this.status.visible = text != null
        if (text == null) return
        this.statusLabel.label = text
        this.progress.fraction = fraction
    }
    cancel() {
        this.#task?.cancel()
        this.#task = null
        this.#status(null)
        if (this.#state === 'preparing') this.#setState('stopped')
    }
    // Downloads the chosen voice if it is not there yet. False if cancelled.
    async #ensureVoice() {
        const voice = this.#voice
        if (!voice) throw new Error(_('No voice is available'))
        if (voice.installed) return true
        if (this.#task) return false
        const text = _('Downloading voice…')
        this.#status(text, 0)
        const task = this.#task = install(voice.id, f => this.#status(text, f))
        try {
            if (!await task.done) return false
        } finally {
            if (this.#task === task) {
                this.#task = null
                this.#status(null)
            }
        }
        voiceList = null
        this.#list = await voices()
        this.#voice = this.#list.find(v => v.id === voice.id)
        this.#fill()
        return true
    }

    // Moves in the book run one after another. A command given while the next
    // chapter loads waits for it, and then acts from there.
    #move(signal) {
        const result = this.#moves.then(() => this.emit(signal))
        this.#moves = result.catch(() => {})
        return result
    }
    async #play(signal) {
        const turn = ++this.#turn
        this.#setState('preparing')
        // Queued before the first wait: if another command replaces this
        // one, the move still happens, and only the newest one speaks.
        const moved = this.#move('init').then(() => this.#move(signal))
        moved.catch(() => {}) // reported where it is awaited
        await this.#client.stop()
        if (!await this.#ensureVoice() || turn !== this.#turn) return
        const ssml = await moved
        if (turn === this.#turn) await this.#speak(ssml, turn)
    }
    async #speak(ssml, turn) {
        this.#setState('playing')
        while (turn === this.#turn) {
            if (!ssml) {
                const moved = await this.#move('next-section')
                if (turn !== this.#turn) return
                if (!moved) return this.stop()
                await this.#move('init')
            } else {
                let end
                for await (const { mark, message } of await this.#client.speak(ssml)) {
                    if (turn !== this.#turn) return
                    if (mark) await this.emit('highlight', mark)
                    else end = message
                }
                if (end !== 'END') return
            }
            if (turn !== this.#turn) return
            ssml = await this.#move('forward')
        }
    }
    #run(promise) {
        promise.catch(e => this.#error(e))
    }
    toggle() {
        if (this.#state === 'playing' || this.#state === 'preparing') this.pause()
        else this.#run(this.#play(this.#state === 'paused' ? 'resume' : 'start'))
    }
    pause() {
        this.#turn++
        this.#setState('paused')
        this.#run(this.#client.stop())
    }
    stop() {
        this.#turn++
        this.#setState('stopped')
        this.#run(this.#client.stop())
    }
    #restart() {
        if (this.#state === 'playing' || this.#state === 'preparing')
            this.#run(this.#play('resume'))
    }
    #skip(signal) {
        if (this.#state === 'playing' || this.#state === 'preparing')
            this.#run(this.#play(signal))
        else if (this.#state === 'paused')
            this.#run(this.#move('init').then(() => this.#move(signal + '-paused')))
        else this.#run(this.#play('start'))
    }
    backward() {
        this.#skip('backward')
    }
    forward() {
        this.#skip('forward')
    }
    // Speaks SSML that the viewer made, such as "speak from here".
    speak(ssml) {
        const turn = ++this.#turn
        this.#run((async () => {
            this.#setState('preparing')
            await this.#client.stop()
            if (!await this.#ensureVoice() || turn !== this.#turn) return
            await this.#speak(await ssml, turn)
        })())
    }

    #error(e) {
        console.error(e)
        this.#turn++
        this.#setState('stopped')
        this.root?.error?.(_('Read Aloud Error'), e?.message ?? String(e))
    }
    kill() {
        this.#turn++
        this.emit = () => {}
        this.#task?.cancel()
        this.#run(this.#client.stop())
    }
})
