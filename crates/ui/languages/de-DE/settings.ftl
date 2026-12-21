settings-title = Einstellungen
settings-theme = Darstellung
settings-ui_scale_percent = Text und Bedienelemente
settings-scale_hint = Wähle die Größe für jetzt und nach dem Neustart. Mit Strg + Plus und Strg + Minus änderst du den Zoom vorübergehend.
settings-panel_reserve = Speicherplatzreserve
settings-reserve_hint = So viel Platz soll nach dem Speichern der maskierten Shop- und Ortsausschnitte frei bleiben. Offene Entwürfe behalten ihre Dateien.
settings-version_title = Spielversion beim Import
settings-version_hint = Prüfe die Spielversion erneut, wenn die letzte erfolgreiche Prüfung länger zurückliegt. Bei 0 zählt nur eine zeitgleiche Prüfung. Die Altersgrenze für Berichte bleibt unverändert.
settings-version_saved = Gespeicherte Grenze · { $number } min
settings-version_age = Höchstalter (0 bis 30)
settings-version_save = Zeitgrenze speichern
settings-version_invalid = Gib eine ganze Zahl von 0 bis 30 ein.
settings-dark = Dunkel
settings-light = Hell
settings-high_contrast = Hoher Kontrast
settings-worker_unavailable = Speichern fehlgeschlagen. Der Hintergrunddienst für die Einstellungen ist nicht verfügbar.
settings-system = Systemeinstellung übernehmen
settings-stock_title = Prüftoleranz für SCU
settings-stock_explanation = Eine große Abweichung liegt nur vor, wenn beide Grenzen überschritten sind. Änderungen gelten ab der nächsten Prüfung. Eingegebene Mengen bleiben erhalten.
settings-stock_percent = Prozentuale SCU-Abweichung (0 bis 20)
settings-stock_minimum = Absoluter SCU-Mindestwert (0 bis 16)
settings-stock_save = SCU-Toleranz speichern
settings-stock_invalid = Gib einen ganzzahligen Prozentsatz von 0 bis 20 und einen genauen SCU-Mindestwert von 0 bis 16 ein. Ungültige oder weniger strenge Werte werden nicht übernommen.
settings-submission = Übermittlungsmodus und Alter der Beobachtung
settings-submission_explanation = Der Modus gilt nur für neue Freigaben. Berichte in der Warteschlange behalten das bei der Freigabe gewählte Konto und den Modus. Entwicklungsversionen verwenden standardmäßig den Testmodus, reguläre Versionen nach der Einrichtung den Produktivmodus.
settings-mode_default = Vorgabe aus Version und Einrichtung verwenden
settings-mode_dry = Testmodus für künftige Freigaben
settings-mode_production = Produktivmodus für künftige Freigaben
settings-age_explanation = Für das Alter der Beobachtung und die Gültigkeit der Bestätigung gelten jeweils 60 Minuten. Du kannst diese Fristen nur verkürzen. Die feste Obergrenze von 24 Stunden gilt immer.
settings-current_age = Aktuelle Altersgrenze für Beobachtungen:
settings-seconds = Sekunden
settings-language = Sprache
settings-language_system = Systemsprache übernehmen
settings-language_hint = Wähle die Sprache der Benutzeroberfläche. Die Spielsprache bleibt unverändert.
settings-language_english = English (UK)
settings-language_german = Deutsch
settings-invalid_value = Die Einstellung „{ $setting }“ konnte nicht gelesen werden. Stattdessen gilt „{ $default }“.
settings-invalid_number = Für „{ $setting }“ ist der Wert { $rejected } ungültig. Stattdessen gilt { $default }.
settings-observation_age_limit = Altersgrenze für Beobachtungen
settings-fallback = der Standardwert

settings-folder_title = Vorschau für den Screenshot-Ordner

settings-folder_scope = Die Vorschau zählt Dateien nach Änderungszeit. Kopien können eine andere Aufnahmezeit haben. Es wird nichts importiert oder gespeichert.

settings-folder_directory = Screenshot-Ordner

settings-folder_path = Gib den vollständigen Pfad zu einem Ordner ein.

settings-folder_recursive = Unterordner einbeziehen

settings-folder_types = Dateiendungen

settings-folder_hint = Leer lassen für PNG, JPG, JPEG und BMP oder Endungen mit Kommas trennen. HDR-Formate zählen immer mit.

settings-folder_cutoff = Nur Dateien neuer als (UTC)

settings-folder_format = Verwende TT.MM.JJJJ HH:MM:SS oder lass das Feld für die letzten 24 Stunden leer.

settings-folder_date_error = Gib ein gültiges Datum mit Uhrzeit in UTC ein, z. B. 31.01.2026 14:30:00.

settings-folder_invalid = Gib Endungen ohne Punkte und Schrägstriche ein, z. B. png, jpg.

settings-folder_start = Dateien prüfen

settings-folder_stop = Vorschau abbrechen

settings-folder_waiting = Dateien werden gezählt…

settings-folder_cancelled = Vorschau abgebrochen.

settings-folder_busy = Vorschau nicht verfügbar. Versuche es gleich noch einmal.

settings-folder_unavailable = Der Ordner ist nicht verfügbar oder sein Ziel hat sich geändert. Prüfe den Pfad und die Zugriffsrechte.

settings-folder_clock = Prüfe die Systemzeit und versuche es erneut.

settings-folder_older = Ältere Dateien in die Schätzung einbeziehen

settings-folder_age = Beobachtungen, die älter als 24 Stunden sind, kannst du nicht senden.

settings-folder_unknown = Kein Spielkanal im Pfad erkannt.

settings-folder_channel = Spielkanal aus dem Pfad · { $channel }

settings-folder_policy = Spielkanal für diese Vorschau

settings-folder_automatic = Aus dem Pfad

settings-folder_ask = Für jedes Bild fragen

settings-folder_unmapped = UEX-Zuordnung nicht verfügbar.

settings-folder_target = Vorschau · { $channel } → { $environment }

settings-folder_pending = Wähle in der Warteschlange für jedes Bild einen Spielkanal.

settings-folder_counts = Geschätzt einbezogen { $included } · Nach Datum übersprungen { $skipped }

settings-folder_bound = Stichtag { $time }

settings-folder_oldest = Älteste übersprungene Datei · { $time }

settings-folder_uncertain = Älteste übersprungene Datei · { $time } (unbestätigt)

settings-folder_issues = Verknüpfungen { $links } · Nicht lesbar { $unavailable } · Ungültige Zeiten { $invalid } · Geänderte Ziele { $changed }

# Folder list. Live announcement for entry $number with its localised $status.
settings-folder_status = Ordner { $number } · { $status }

# Folder list. The local settings worker is no longer available.
settings-folder_check_stopped = Ordnerprüfung gestoppt · Starte Tallyline neu

settings-folder_check = Ordner { $number } prüfen

settings-folder_cancel_check = Prüfung für Ordner { $number } abbrechen

settings-folder_available = Ordner bei der letzten Prüfung erreichbar

settings-folder_missing = Ordner fehlt · Pfad prüfen

settings-folder_denied = Zugriff verweigert · Ordnerberechtigungen prüfen

settings-folder_redirected = Ordnerziel geändert · Pfad überprüfen

settings-folder_check_failed = Ordnerprüfung fehlgeschlagen · Erneut versuchen

settings-folder_check_busy = Ordnerprüfung nicht verfügbar · Versuche es gleich noch einmal

settings-folder_check_cancelled = Ordnerprüfung abgebrochen.

settings-folder_keep_bound = Für diese Sitzung gelten deine Dateifilter, deine Kanalwahl und die Zeitgrenze der Vorschau.

settings-folder_keep_all = Für diese Sitzung gelten deine Dateifilter und deine Kanalwahl für alle Aufnahmezeiten.

settings-folder_show = Pfad für Ordner { $number } anzeigen

settings-folder_hide = Pfad für Ordner { $number } ausblenden

settings-folder_location = Pfad für Ordner { $number }

settings-folder_deactivated = Ordner { $number } deaktiviert.

settings-folder_activated = Ordner { $number } aktiviert.

settings-folder_list = Ordner für diese Sitzung

settings-folder_temporary = Diese Ordnerliste wird beim Schließen geleert. Der Import startet nur auf deine Anforderung.

settings-folder_import_all = Aus allen aktiven Ordnern importieren

settings-folder_import = Aus Ordner { $number } importieren

settings-folder_cancel_all = Ordnerimport abbrechen

settings-folder_cancel = Import aus Ordner { $number } abbrechen

settings-folder_importing_all = Import aus aktiven Ordnern läuft…

settings-folder_importing = Import aus Ordner { $number } läuft…

settings-folder_cancelling = Import wird beendet. Bereits importierte Bilder bleiben in der Warteschlange.

settings-folder_privacy = Beim Import speichert Tallyline den ursprünglichen Dateipfad, den Hash und Aufnahmedaten lokal, auch in Sicherungen. Tallyline kann die Spielversion bei UEX abfragen. Bilder und Pfade werden dabei nicht gesendet.

settings-folder_not_started = Der Import konnte nicht starten. Prüfe die Einstellungen und versuche es erneut.

settings-folder_unavailable_import = Der Ordnerimport ist nicht verfügbar. Du kannst weiterhin die Vorschau nutzen.

settings-folder_empty = Keine Ordner hinzugefügt.

settings-folder_destination = { $channel } → { $environment }

settings-folder_edit_filters = Filter für Ordner { $number } bearbeiten

settings-folder_filters = Filter für Ordner { $number }

settings-folder_apply_filters = Filter für Ordner { $number } übernehmen

settings-folder_cancel_filters = Filteränderungen für Ordner { $number } verwerfen

settings-folder_applied_filters = Filter für Ordner { $number } übernommen.

settings-folder_edit_date = Neuer Stichtag (UTC)

settings-folder_edit_format = Verwende TT.MM.JJJJ HH:MM:SS. Lass das Feld leer, um den bisherigen Stichtag beizubehalten.

settings-folder_require_date = Lege einen Stichtag im Format TT.MM.JJJJ HH:MM:SS fest.

settings-folder_any_age = Dateien jeden Alters einbeziehen

settings-folder_list_length = Die Liste darf mit Kommas und Leerzeichen höchstens 256 Zeichen lang sein.

settings-folder_list_empty = Entferne überflüssige Kommas oder gib an jeder Stelle eine Dateiendung ein.

settings-folder_list_control = Entferne Steuerzeichen aus der Liste der Dateiendungen.

settings-folder_edit_channel = Spielkanal für Ordner { $number }

settings-folder_entry = Ordner { $number }

settings-folder_enable = Ordner { $number } aktivieren

settings-folder_disable = Ordner { $number } deaktivieren

settings-folder_remove = Ordner { $number } entfernen

settings-folder_enabled = Import aktiviert

settings-folder_disabled = Import deaktiviert

settings-folder_manual = Automatischer Import aus

settings-folder_direct = Nur oberste Ebene

settings-folder_all_dates = Alle Aufnahmezeiten

settings-folder_removed = Ordner aus der Liste entfernt. Dateien bleiben unverändert.

settings-folder_add = Ordner für diese Sitzung hinzufügen

settings-folder_added = Ordner für diese Sitzung hinzugefügt.

settings-folder_checking = Ordner wird geprüft…

settings-folder_duplicate = Dieser Ordner ist bereits in der Liste.

settings-folder_changed = Die Ordnerliste hat sich geändert. Prüfe deine Auswahl.

settings-space_action = OCR-Speicher prüfen
settings-space_low = Zu wenig Platz für OCR-Dateien. Schaffe Platz auf dem Datenlaufwerk oder ändere die Reserve in den Einstellungen.
settings-space_unknown = Der freie Platz konnte nicht ermittelt werden. Prüfe den Zugriff auf das Datenlaufwerk.
settings-space_retry = Freien Platz erneut prüfen
