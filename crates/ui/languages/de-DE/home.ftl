home-title = Arbeitsbereich
home-imports =
    { $count ->
        [one] { $number } importiertes Bild prüfen
       *[other] { $number } importierte Bilder prüfen
    }
home-loading = Gespeicherte Entwürfe werden geladen…
home-no_screenshots = Keine manuellen Entwürfe mit Screenshot
home-reference_hint = Aktualisiere die Terminalliste für deinen Spielkanal, bevor du Preise eingibst.
home-reference_action = Referenzdaten prüfen
home-manual_hint = Wähle Terminal und Handelsseite, um einen Entwurf anzulegen und einen Screenshot anzuhängen.
home-resume_hint = Öffne einen Entwurf, um einen Screenshot anzuhängen, oder beginne einen neuen Bericht.
home-manual_action = Manuelle Eingabe öffnen
home-screenshots = Entwürfe mit Screenshot
home-check_region = Screenshot-Ausschnitt prüfen und speichern
home-check_time = Beobachtungszeit bestätigen
home-confirmed = Ausschnitt und Zeitpunkt bestätigt
home-choose_draft = Zum Wechseln des Entwurfs öffne die manuelle Eingabe.
home-draft = Entwurf { $report } · { $context }
home-more_drafts = Weitere Entwürfe findest du in der manuellen Eingabe.
home-ocr_title = Gespeicherte OCR-Entwürfe
home-ocr_merge_open = Gespeicherte Entwürfe vergleichen
home-ocr_merge_close = Entwurfsvergleich ausblenden
home-ocr_merge_scope = Vergleiche gespeicherte Werte und prüfe die Seitenfolge. Wähle vor der Zusammenführung für jeden Unterschied einen Entwurf.

home-ocr_order_check = Gemeinsame Seitenfolge prüfen
home-ocr_order_scope = Prüfe die gespeicherten maskierten Bilder auf Lücken. Prüfe die Abschnittsüberschriften separat.
home-ocr_order_failed = Seitenfolge konnte nicht geprüft werden. Prüfe, ob die gespeicherten Bilder verfügbar sind, und versuche es erneut.
home-ocr_order_clear = Die gemeinsame Scrollstrecke hat keine Lücken.
home-ocr_order_gaps = Die gemeinsame Scrollstrecke hat Lücken. Prüfe die folgenden Seiten.
home-ocr_order_unknown = Einige Positionen sind unklar. Diese Seiten stehen am Ende. Lücken sind möglich.
home-ocr_order_missing = Scrollposition für diese Seite unbekannt.
home-ocr_order_back = Vorherige Seite der Gesamtfolge
home-ocr_order_next = Nächste Seite der Gesamtfolge
home-ocr_order_position = Gesamtfolge · Seite { $number } von { $total }
home-ocr_order_source = Quellseite { $number }
home-ocr_merge_next = Nächster Vergleichsentwurf
home-ocr_merge_previous = Vorheriger Vergleichsentwurf
home-ocr_merge_candidate = Vergleichsentwurf { $number } von { $total }
home-ocr_merge_ask = Mit OCR-Entwurf { $report } vergleichen
home-ocr_merge_changed = Ein Entwurf wurde geändert. Öffne ihn erneut und wiederhole den Vergleich.
home-ocr_merge_grouping = Wähle einen anderen Entwurf mit gleichem Terminal, gleicher Marktseite, gleichem Kanal und Ziel sowie eigenen Quellseiten.
home-ocr_merge_unavailable = Vergleich fehlgeschlagen. Prüfe beide Entwürfe und versuche es erneut.
home-ocr_merge_pages = Quellseiten insgesamt · { $number }
home-ocr_merge_earliest = Frühere Beobachtung · { $time }
home-ocr_merge_version = Prüfe vor dem Zusammenführen die Spielversionen.
home-ocr_merge_equal = Die ausgewählten Feldwerte stimmen überein.
home-ocr_merge_back = Vorheriger Unterschied
home-ocr_merge_forward = Nächster Unterschied
home-ocr_merge_position = Unterschied { $number } von { $total }
home-ocr_merge_sizes = Frachtgrößen · { $value } SCU
home-ocr_merge_missing = Frachtgrößen · { $reason }
home-ocr_list_error = Die Liste der gespeicherten OCR-Entwürfe konnte nicht gelesen werden.
home-ocr_open = OCR-Entwurf { $report } ansehen
home-ocr_close = OCR-Entwurf { $report } schließen
home-ocr_error = Der gespeicherte OCR-Entwurf konnte nicht geöffnet werden.
home-ocr_loading = Gespeicherte Felder werden geladen…
home-ocr_page = Seite { $number } von { $total }
home-ocr_previous = Vorherige OCR-Entwürfe
home-ocr_next = Weitere OCR-Entwürfe
home-ocr_scope = Die ursprünglichen Messwerte sind schreibgeschützt. Beim Speichern deiner Entscheidung wird nichts an UEX gesendet.
home-ocr_saved = Gespeichert am { $time }
home-ocr_observed = Älteste Aufnahme · { $time }
home-ocr_time_check = Mindestens eine Aufnahmezeit muss noch geprüft werden.
home-ocr_fresh = Die Beobachtung liegt innerhalb der Altersgrenze.
home-ocr_age_required = Die Beobachtung ist älter als erlaubt. Bestätige ihr Alter, wenn die Werte noch gelten.
home-ocr_age_expired = Die Altersbestätigung ist abgelaufen. Bestätige das Alter erneut, wenn die Werte noch gelten.
home-ocr_age_confirmed = Alter der Beobachtung bestätigt.
home-ocr_age_until = Altersbestätigung gültig bis { $time }
home-ocr_confirm_age = Alter der Beobachtung bestätigen
home-ocr_saving_time = Deine Entscheidung wird gespeichert…
home-ocr_time_failed = Die gespeicherte Entscheidung konnte nicht geprüft werden. Öffne den Entwurf erneut, um sie zu prüfen.
home-ocr_earlier = Deine Beobachtungszeit · { $time }
home-ocr_change_time = Frühere Zeit eingeben
home-ocr_cancel_time = Zeitänderung abbrechen
home-ocr_time_input = Frühere Beobachtungszeit (UTC)
home-ocr_time_format = Verwende TT.MM.JJJJ HH:MM:SS. Beim Speichern verfällt eine vorhandene Altersbestätigung. Du kannst die Zeit nur vorverlegen.
home-ocr_time_invalid = Gib eine gültige UTC-Zeit vor der aktuellen Beobachtung ein, z. B. 31.01.2026 14:30:00.
home-ocr_apply_time = Frühere Zeit speichern
home-ocr_time_too_old = Diese Zeit ist zu alt für die Freigabe. Wenn du sie speicherst, bleibt die Freigabe dieses Entwurfs dauerhaft gesperrt.
home-ocr_target = Quelle beim Speichern · { $channel } · { $environment }
home-ocr_version_missing = Beim Speichern dieses Entwurfs war keine Spielversion verfügbar.

# Workspace overview. Saved captures disagree or a source needs review.
home-ocr_version_check = Prüfe die Spielversion des Berichts. Die gespeicherten Zeiten ergeben keine eindeutige Version.

# Workspace overview. At least one saved label is missing.
home-ocr_version_unknown = In den gespeicherten Belegen fehlt eine Spielversion. Prüfe den Bericht vor der Freigabe.

# Workspace overview. $version is the common label across all sources.
home-ocr_version_saved = Gespeicherte Spielversion des Berichts · { $version }

# Workspace overview. $version is the common label with provisional evidence.
home-ocr_version_provisional = Vorläufige Spielversion des Berichts beim Speichern · { $version }

# Workspace overview. The queue has no successful game version observation.
home-ocr_version_waiting = Warte auf Versionsdaten für diese Umgebung.

# Workspace overview. The latest fetch returned no version for the frozen target.
home-ocr_version_unavailable = UEX hat für diese Umgebung keine Spielversion veröffentlicht. Die Freigabe ist gesperrt.

# Workspace overview. $version is the most recently observed label in the frozen UEX environment.
home-ocr_version_changed = Prüfe die Spielversion des Berichts. UEX meldete zuletzt { $version } für diese Umgebung.
home-ocr_compared = Mit lokalen Referenzdaten verglichen am { $time }
home-ocr_coverage = Preis und Bestand · Verglichen { $compared } · Ohne Vergleichswert { $missing } · Nicht auswertbar { $inconclusive } · Offen { $unset }
home-ocr_findings = Hinweise vom Speichern anzeigen
home-ocr_hide_findings = Gespeicherte Hinweise ausblenden
home-ocr_no_catalogue = Beim Speichern war kein Katalogvergleich möglich.
home-ocr_assortment = Beim Speichern · Nicht beobachtet { $first } · Auf dieser Seite nicht gelistet { $second }
home-ocr_empty_side = Beim Speichern · UEX listete auf dieser Seite keine Waren · Eindeutig zugeordnet { $number }
home-ocr_side_finding = Beim Speichern · { $name }
home-ocr_previous_findings = Vorherige Hinweise
home-ocr_next_findings = Weitere Hinweise
home-ocr_finding_page = Hinweise · Seite { $number } von { $total }
home-ocr_commodity = Ware · UEX-ID { $commodity }
home-ocr_sizes_omitted = Frachtgrößen für Ware { $commodity } · Nicht gesendet – keine Größen übernommen
home-ocr_size_limit = Größen prüfen. Laut lokalen Daten liegt das Terminallimit bei { $number } SCU.
home-ocr_area = Bereich { $first } von { $second }
home-ocr_possible = Mögliche Werte
home-ocr_source = Seite { $first } · Karte { $second }
home-ocr_typed = Manuell eingegeben
home-ocr_unassessed = Erkennungssicherheit noch nicht bewertet. Prüfe das Original.
home-ocr_alternatives = Vergleiche die möglichen Lesarten.
home-ocr_zero_price = Korrektur erforderlich. Der Preis muss größer als null sein.
home-ocr_read_error = Korrektur erforderlich. Prüfe das Original.
home-ocr_correction = Korrektur erforderlich. Kein Wert ausgewählt.
home-ocr_unset = Kein Wert gewählt
home-ocr_no_rows = Es wurden noch keine Warenzeilen ausgewählt.
home-ocr_row = Ware { $number } von { $total }
home-ocr_previous_row = Vorherige Ware
home-ocr_next_row = Nächste Ware
home-ocr_previous_source = Vorherige Quellseite
home-ocr_next_source = Nächste Quellseite
home-ocr_source_position = Quellseite { $number } von { $total }
home-ocr_cards = Ursprüngliche Karten anzeigen
home-ocr_hide_cards = Ursprüngliche Karten ausblenden
home-ocr_card_scope = Hier siehst du auch ausgeschlossene Karten. Blende die maskierte Seite ein, um die einzelnen Felder zu prüfen.
home-ocr_use_price = Diesen Preis für Ware { $commodity } übernehmen
home-ocr_use_stock = Diesen Bestand für Ware { $commodity } übernehmen

home-ocr_use_sizes = Diese Frachtgrößen für Ware { $commodity } übernehmen
home-ocr_edit_status = Status für Ware { $commodity } auswählen
home-ocr_hide_status = Statusauswahl für Ware { $commodity } ausblenden
home-ocr_clear_status = Status für Ware { $commodity } löschen
home-ocr_omit_sizes = Frachtgrößen für Ware { $commodity } weglassen
home-ocr_selected_sizes = Frachtgrößen für Ware { $commodity } · { $sizes } SCU · { $source }
home-ocr_price_source = Aktuelle Preisquelle für Ware { $commodity }
home-ocr_stock_source = Aktuelle Bestandsquelle für Ware { $commodity }
home-ocr_edit_price = Preis für Ware { $commodity } bearbeiten
home-ocr_edit_stock = Bestand für Ware { $commodity } bearbeiten
home-ocr_new_price = Preis für Ware { $commodity }
home-ocr_new_stock = Bestand für Ware { $commodity }
home-ocr_edit_hint = Gib einen Wert ein oder leere das Feld. Die Originalkarte bleibt unverändert.
home-ocr_save_amount = Arbeitswert speichern
home-ocr_clear_amount = Arbeitswert entfernen
home-ocr_cancel_amount = Bearbeitung abbrechen
home-ocr_source_failed = Die gespeicherte Auswahl für Ware { $commodity } ließ sich nicht prüfen. Öffne den Entwurf zur Kontrolle erneut.
home-ocr_previous_card = Vorherige Originalkarte
home-ocr_next_card = Nächste Originalkarte
home-ocr_card_position = Originalkarte { $number } von { $total }
home-ocr_original_id = UEX-ID { $commodity }
home-ocr_selected_id = Gewählte UEX-ID { $commodity }
home-ocr_show_source = Maskierte Seite { $number } anzeigen
home-ocr_hide_source = Maskierte Seite { $number } ausblenden
home-ocr_retry_source = Maskierte Seite { $number } erneut laden
home-ocr_loading_source = Maskierte Ausschnitte werden geladen…
home-ocr_missing_source = Die maskierten Ausschnitte sind nicht verfügbar. Die Feldwerte bleiben sichtbar.
home-ocr_source_ready = Maskierte Orts- und Shopausschnitte geladen.

home-ocr_split_open = OCR-Entwurf teilen
home-ocr_split_scope = Die frühesten Aufnahmen bleiben hier. Die übrigen kommen in einen neuen lokalen Entwurf. Ausgewählte Werte folgen ihrer Quellseite. Bei Waren in beiden Entwürfen bleiben Eingaben und Status hier.
home-ocr_split_less = Eine Aufnahme weniger behalten
home-ocr_split_more = Eine Aufnahme mehr behalten
home-ocr_split_position = Trennstelle { $number } von { $total }
home-ocr_split_count = { $number } von { $total } Aufnahmen bleiben in diesem Entwurf.
home-ocr_split_last = Letzte verbleibende Seite · Quellseite { $number }
home-ocr_split_first = Erste verschobene Seite · Quellseite { $number }
home-ocr_split_review = Eine vorverlegte Uhrzeit gilt für beide Entwürfe. Prüfe Alter, Abschnitte, angeschnittene Waren und Katalog erneut. Gruppenhinweise lassen sich keiner Seite zuordnen. Es wird nichts gesendet.
home-ocr_split_save = Als zwei Entwürfe speichern
home-ocr_split_cancel = Teilung abbrechen
home-ocr_split_saving = Beide Entwürfe werden gespeichert…
home-ocr_split_failed = Teilung fehlgeschlagen. Prüfe die gespeicherten Bilder und versuche es erneut.
home-ocr_split_stale = Der Entwurf wurde geändert oder ist abgelaufen. Öffne ihn vor dem Teilen erneut.
home-ocr_split_done = OCR-Entwurf { $report } wurde erstellt. Prüfe beide Entwürfe einzeln.

home-ocr_combine_use = Wert aus Entwurf { $report } übernehmen
home-ocr_combine_unique = Nur Entwurf { $report } enthält diese Ware. Seine Werte bleiben ausgewählt.
home-ocr_combine_selected = Entwurf { $report } ausgewählt
home-ocr_combine_choose = Wähle für dieses Feld eine Quelle. Ein leeres Feld löscht den Wert.
home-ocr_combine_review = Zusammenführung prüfen
home-ocr_combine_back = Zurück zu den Unterschieden
home-ocr_combine_summary = Entwurf { $report } wird geschlossen. Alle Quellseiten wechseln zu Entwurf { $context }.
home-ocr_combine_scope = Nur die ausgewählten Arbeitswerte bleiben erhalten. Die Originalkarten bleiben verfügbar. Prüfe Alter, Spielversion, Abschnitte und Katalog erneut. Es wird nichts gesendet.
home-ocr_combine_save = In Entwurf { $report } zusammenführen
home-ocr_combine_failed = Zusammenführung fehlgeschlagen. Prüfe die gespeicherten Bilder und versuche es erneut.
home-ocr_combine_saving = Entwürfe werden zusammengeführt…
home-ocr_combine_done = In OCR-Entwurf { $report } zusammengeführt. Prüfe den gemeinsamen Entwurf.
home-ocr_combine_invalid = Zusammenführung nicht möglich. Prüfe die 24-Stunden-Grenze und öffne beide Entwürfe erneut.

home-ocr_version_use = Spielversion { $version } für diesen Entwurf übernehmen
home-ocr_version_selected = Gewählte Spielversion des Berichts · { $version }
home-ocr_version_obsolete = Die aktuelle Spielversion { $version } passt nicht zu den Aufnahmezeiten. Die Freigabe ist gesperrt.
home-ocr_version_resolved = Durch spätere Beobachtungen bestätigte Spielversion · { $version }
home-ocr_version_choice = Prüfe vor der Auswahl die Aufnahmezeiten. Die Auswahl gilt für den gesamten Entwurf. Die ursprünglichen Messwerte bleiben erhalten.
home-ocr_version_saving = Spielversion wird lokal gespeichert…
home-ocr_version_failed = Spielversion konnte nicht gespeichert werden. Prüfe den Entwurf und den Versionsverlauf erneut.
