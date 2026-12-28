# Smithy Hub

**Installiert, aktualisiert und öffnet die Smithy-Apps.** Für macOS, Windows und Linux, auf Deutsch und Englisch.

[English](README.md) · Deutsch

![Smithy Hub](assets/screenshot.webp)

| App | Was sie tut |
| --- | --- |
| [PDF Smithy](https://github.com/JustSomeInu/pdf-smithy/blob/main/README.de.md) | PDFs zusammenfügen, verkleinern, schwärzen und lesen |
| [Image Smithy](https://github.com/JustSomeInu/image-smithy/blob/main/README.de.md) | Bilder umwandeln, verkleinern und skalieren |
| [Shrink Smithy](https://github.com/JustSomeInu/shrink-smithy/blob/main/README.de.md) | Videos verkleinern |
| [Download Smithy](https://github.com/JustSomeInu/download-smithy/blob/main/README.de.md) | Videos und Musik aus dem Netz speichern |
| [Cut Smithy](https://github.com/JustSomeInu/cut-smithy/blob/main/README.de.md) | Videos ohne Qualitätsverlust schneiden und verbinden |
| [Record Smithy](https://github.com/JustSomeInu/record-smithy/blob/main/README.de.md) | Bildschirm als Video, GIF oder Bild aufnehmen |
| [Audio Smithy](https://github.com/JustSomeInu/audio-smithy/blob/main/README.de.md) | Ton aufnehmen und bearbeiten, Sprache zu Text machen |
| [Rename Smithy](https://github.com/JustSomeInu/rename-smithy/blob/main/README.de.md) | Dateien umbenennen und sortieren, Fotos von Karten kopieren |

Der Hub ist freiwillig: Jede App läuft, installiert und aktualisiert sich auch ohne ihn. Er braucht kein Konto und
tut nichts im Hintergrund.

## Download

Die Datei für das eigene System steht unter [Neueste Version](https://github.com/JustSomeInu/smithy-hub/releases/latest).

| System | Datei |
| --- | --- |
| macOS (Apple-Chip) | `Smithy-Hub_<Version>_aarch64.dmg` |
| Windows (64 Bit) | `Smithy-Hub_<Version>_x64-setup.exe` |
| Linux (64 Bit) | `Smithy-Hub_<Version>_amd64.AppImage` |

Zum Prüfen eines Downloads `SHA256SUMS.txt` von derselben Seite daneben legen und
`sha256sum -c --ignore-missing SHA256SUMS.txt` ausführen (macOS: `shasum -a 256 -c --ignore-missing SHA256SUMS.txt`).
Unter Windows das Ergebnis von `Get-FileHash <Datei>` in PowerShell mit der Liste vergleichen.

### Erster Start

Die Apps sind nicht mit einem bezahlten Zertifikat signiert, deshalb warnen macOS und Windows einmal.

- **macOS:** Die App öffnen und die Warnung schließen. Dann unter **Systemeinstellungen → Datenschutz & Sicherheit**
  bis zum Hinweis auf Smithy Hub blättern und **Dennoch öffnen** wählen.
- **Windows:** Erscheint SmartScreen, **Weitere Informationen** und dann **Trotzdem ausführen** wählen.
- **Linux:** Die `.AppImage` ausführbar machen (Dateieigenschaften oder `chmod +x`) und starten.

## Was die Knöpfe tun

| Knopf | Was er tut |
| --- | --- |
| Nach Updates suchen | Fragt GitHub nach der neuesten Version jeder App. Das geschieht auch beim Öffnen des Hubs. |
| Installieren, Aktualisieren | Lädt die App, prüft die Datei und installiert sie. |
| Alle aktualisieren | Erscheint ab zwei Updates und installiert sie nacheinander. |
| Öffnen | Startet die App. |
| Neu in … | Zeigt vor dem Installieren, was eine Version bringt. |
| Zurück zu … | Installiert die Version vor der jetzigen. Erscheint, wenn es eine gibt. |
| Entfernen | Entfernt die App nach Rückfrage. Einstellungen und eigene Dateien bleiben. |
| Sprache (oben) | **Automatisch** folgt dem System; sonst Englisch oder Deutsch für alle Apps. Gilt ab dem nächsten Start einer App. |
| Sichern, Wiederherstellen (unter der Liste) | Speichert die Einstellungen aller Apps in einer Datei oder übernimmt sie daraus. |

Weitere Einstellungen hat der Hub nicht.

## Einstellungen sichern oder auf einen anderen Computer mitnehmen

**Sichern…** schreibt eine Datei. Auf dem anderen Computer **Wiederherstellen…** wählen oder die Datei ins Fenster
ziehen, dann die Apps auswählen. Diese vorher schließen. **Rückgängig** im letzten Fenster holt den alten Stand zurück.

- **In der Datei:** Einstellungen, gespeicherte Voreinstellungen, Wasserzeichen-Texte und Namen gewählter Ordner. Der
  Benutzerordner steht darin als `{home}` oder `{videos}`. So bleibt der Benutzername draußen, und jedes System nimmt seine eigenen Ordner.
- **Nicht in der Datei:** Anmeldedaten, Cookies, Proxy, Zusatzoptionen für Downloads, gewählte Kamera und Mikrofon,
  Unterschriften, gefolgte Konten und Dateilisten. Für gefolgte Konten hat Download Smithy eine eigene Sicherung.
- Ein Ordner auf einem Laufwerk, das der andere Computer nicht hat, wird ausgelassen und gemeldet.
- PDF Smithy muss in der aktuellen Version einmal geöffnet worden sein, bevor sich seine Einstellungen sichern lassen.

## Gut zu wissen

- **Zurück** behält die Einstellungen; solche, die nur die neuere Version kennt, können verloren gehen.
- Ins Fenster gezogene Dateien lassen sich in jeder passenden Smithy-App öffnen, die installiert ist und schon einmal geöffnet wurde.
- Eine App mit eigener Sprachwahl behält diese.
- Jeder Download wird mit der Prüfsumme bei GitHub verglichen. Stimmt sie nicht, wird die Datei gelöscht.
- Eine geöffnete App wird unter macOS und Windows nicht ersetzt, damit keine Arbeit verloren geht.
- Unter Linux kommen Apps nach `~/.local/share/smithy-apps` und ins Anwendungsmenü, unter macOS in die Programme, unter Windows nur zum angemeldeten Benutzer.
- Bei Apps, die über das Menü oder den Hub gestartet werden, fragt AppImageLauncher nicht mehr nach dem Integrieren. Eine integrierte App wird gefunden, dort aktualisiert, wo sie liegt, und steht nur einmal im Menü.

## Datenschutz

Der Hub spricht nur mit GitHub, um beim Öffnen oder auf Wunsch nach Versionen zu suchen und Apps zu laden. Sonst wird
nichts gesendet oder gesammelt.

## Lizenz

Copyright © 2026 JustSomeInu. Freie Software unter der [GNU General Public License](LICENSE), Version 3 oder neuer,
ohne jede Gewährleistung. Hinweise für Entwickler stehen in der [englischen Fassung](README.md).
