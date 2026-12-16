# FAQ

## General

### Something isn't working! What can I do?

See [<i>troubleshooting</i>](troubleshooting.md).

## Reading

### What are "locations"?

In Folivox, a book is divided into locations. Each location is 1500 bytes long. This gives you a rough "page count" that is (mostly) independent from the size of the viewport.

Locations are not exact. If you want to reference locations in a book, you should use the *identifiers* provided by Folivox, which are standard [EPUB Canonical Fragment Identifiers (CFI)](https://w3c.github.io/epub-specs/epub33/epubcfi/).

In 1.x and 2.x versions of Folivox, locations were calculated with a entirely different (slower but more precise) method and they are not compatible with the current version.

### How are reading time estimates calculated?

Currently, it simply uses the number of locations — basically, a character count — as a rough estimate. It isn't based on your page turning speed.

### How to use read-aloud?

Use the player bar under the book. Play starts at the page on screen, and `Ctrl`+`Shift`+`Space` plays and pauses. The voice button holds language, model, voice and speed. The headphones button in the header hides the bar.

You can also select text and choose <i>Speak from Here</i>.

The voices run on your computer. A voice is downloaded the first time you use it, into `~/.local/share/folivox` (Flatpak and Snap use their own data folders). Speech Dispatcher is not used.

Books with embedded audio ([EPUB Media Overlays](https://www.w3.org/TR/epub/#sec-media-overlays)) play their own audio instead.

### How to use custom themes?

Themes are defined as JSON files. Here is an example theme:

```json
{
    "label": "Ghostly Mist",
    "light": {
        "fg": "#999999",
        "bg": "#cccccc",
        "link": "#666666"
    },
    "dark": {
        "fg": "#666666",
        "bg": "#333333",
        "link": "#777777"
    }
}
```

To install themes, you need to put them in `~/.config/io.github.errusso.Folivox/themes/`.

When using Flatpak, the files should be placed in `~/.var/app/io.github.errusso.Folivox/config/io.github.errusso.Folivox/themes/`.

When using Snap, the files should be placed in `~/snap/folivox/current/.config/io.github.errusso.Folivox/themes/`.

### Can I set my own custom CSS styles?

You can create a user stylesheet file at `~/.config/io.github.errusso.Folivox/user-stylesheet.css`. If you're using Flatpak, the location should be `~/.var/app/io.github.errusso.Folivox/config/io.github.errusso.Folivox/user-stylesheet.css`. Note that Folivox needs to be restarted for changes to take effect.

Tip: you can use the [`:lang()`](https://developer.mozilla.org/en-US/docs/Web/CSS/:lang) selector to apply different styles for books in different languages.

## Bookmarks & Annotations

### How are notes and bookmarks stored?

Your reading progress, bookmarks, and annotations are saved in `~/.local/share/io.github.errusso.Folivox`.

When using Flatpak, they are placed in `~/.var/app/io.github.errusso.Folivox/data/io.github.errusso.Folivox`.

When using Snap, they are placed in `~/snap/folivox/current/.local/share/io.github.errusso.Folivox`.

The data for each book is stored in a JSON file named after the book's identifier. If you'd like to sync or backup your progress and notes, simply copy these files and everything should just work™.

Inside the JSON file, the structure looks like this:

```javascript
{
  "lastLocation": "epubcfi(/6/12!/4/2/2/2/1:0)", // your reading progress
  "annotations": [
    {
      // EPUB CFI of the highlighted text
      "value": "epubcfi(/6/12!/4/2/2/2,/1:0,/1:286)",
      // highlight color
      "color": "aqua",
      // the highlighted text
      "text": "Good sense is, of all things among men, the most equally distributed; for every one thinks himself so abundantly provided with it, that those even who are the most difficult to satisfy in everything else, do not usually desire a larger measure of this quality than they already possess.",
      // ... and your note
      "note": "Very droll, René."
    },
    // ...
  ],
  "bookmarks": [ /* bookmarks are stored here */ ],
  "metadata": { /* the book's metadata */ }
}
```

The `epubcfi(...)` parts are [EPUB Canonical Fragment Identifiers (CFI)](https://w3c.github.io/epub-specs/epub33/epubcfi/), which is the "standardized method for referencing arbitrary content within an EPUB® Publication."

### How are identifiers generated?

For formats or books without unique identifiers, Folivox will generate one with the prefix `foliate:`, plus the MD5 hash of the file. To speed things up, it only uses up to the first 10000000 bytes of the file. You can run `head -c 10000000 $YOUR_FILE_HERE | md5sum` to get the same hash.

## Security

### Is Folivox secure?

EPUB files are HTML files packaged in a Zip file. They can contain JavaScript and other potentially unsafe content.

Currently, JavaScript and external resources are blocked in Folivox. For additional safeguard against potential vulnerabilities it is recommended to run Folivox in a sandboxed environment, for example, by using the Flatpak package.

In 1.x and 2.x versions of Folivox, JavaScript could be optionally enabled. Do NOT do this if you're using these versions as it is highly insecure.

### Why does it require these Flatpak permissions?

- It requires network access (`--share=network`) for online dictionary, encyclopedia, and translation tools.
- It requires `--socket=pulseaudio` to play the voices, and `--share=network` to download them.
- It requires `--add-policy=Tracker3.dbus:org.freedesktop.Tracker3.Miner.Files=tracker:Documents` in order to access the [Tracker](https://tracker.gnome.org/) database on the host. This allows Folivox to get the locations of files when opening books from the library view.

The permissions listed above are all optional. If you don't need the functionalities provided by these permissions, you should consider overriding them with the `flatpak` command or with tools like [Flatseal](https://github.com/tchx84/flatseal).

## For Publishers and Developers

### Developer Tools

WeKit's Developer Tools can be accessed by going to the primary menu > Inspector, or by pressing <kbd>F12</kbd>. It's recommended that you detach the Developer Tools panel to a separate window; otherwise shortcuts set on the viewer window will interfere with key presses in Developer Tools.
