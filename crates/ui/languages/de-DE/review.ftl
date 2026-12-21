review-stock_tolerance = Gültige Toleranz
review-and = und
review-scu = SCU
review-stock = Bestand · Ware
review-confirm_stock = Bestand bestätigen für Ware
review-policy_scu = Vorläufige Richtwerte aus öffentlichen Beispieldaten: 20 % und 16 SCU. Beide Grenzen kannst du unabhängig voneinander nur senken.
review-title = Preise, Bestände und Status prüfen
review-pending = Die Prüfung wartet auf die zuletzt gespeicherten Werte und Referenzdaten.
review-major_count = stark abweichend
review-working_deviations = Arbeitswerte · Starke Abweichungen { $major } · Leichte Abweichungen { $minor }
review-previous_deviation = Vorherige Abweichung (Umschalt+F8)
review-next_deviation = Nächste Abweichung (F8)
review-minor_count = innerhalb der Toleranz
review-required_count = zu bestätigen
review-unreviewed_count = ungeprüft
review-scope = Vergleiche die Abweichungen mit deiner Quelle. Wenn du einen Wert bestätigst, bleibt der Bericht ein Entwurf.
review-previous = Vorherige Entscheidung (Umschalt+F8)
review-next = Nächste Entscheidung (F8)
review-price = Preis · Ware
review-status = Status · Ware
review-age = Alter zum Prüfzeitpunkt
review-accepted_source = Deine angenommene Meldung
review-average = Durchschnittspreis der Ware
review-no_terminal = Kein Referenzwert für dieses Terminal
review-outdated = Referenzwert veraltet
review-percentage_unavailable = Prozentuale Abweichung nicht verfügbar
review-precision_unavailable = Kein exakter Vergleich möglich
review-difference = Differenz
review-per_scu = pro SCU
review-tolerance = Gültige Preistoleranz
review-major = Große Abweichung
review-minor = Innerhalb der Toleranz · bitte gegenprüfen
review-revoked = Bestätigung aufgehoben · bestätige den aktuellen Wert
review-confirmed = Für diesen Wert bestätigt
review-save_failed = Die Preisbestätigung für Ware { $commodity } konnte nicht gespeichert werden. Prüfe den aktuellen Vergleich.
review-stock_save_failed = Die Bestandsbestätigung für Ware { $commodity } konnte nicht gespeichert werden. Prüfe den aktuellen Vergleich.
review-saving_price = Preisbestätigung wird gespeichert…
review-saving_stock = Bestandsbestätigung wird gespeichert…
review-confirm_price = Preis bestätigen für Ware
review-confirm_status = Status bestätigen für Ware
review-confirm_title = Stimmt dieser Wert?
review-status_value = Statuscode:
review-approve = Genau diesen Wert bestätigen
review-cancel = Abbrechen
review-unreviewed = Ungeprüft
review-required = Bestätigung erforderlich
review-new_price = Der Preis für Ware { $commodity } muss bestätigt werden. Drücke F8 zum Prüfen.
review-new_stock = Der Bestand für Ware { $commodity } muss bestätigt werden. Drücke F8 zum Prüfen.
review-new_status = Der Status für Ware { $commodity } muss bestätigt werden. Drücke F8 zum Prüfen.
review-unavailable = Nicht verfügbar
review-no_preview = Für diesen Entwurf ist keine private Screenshot-Vorschau verfügbar.
review-view_attachment = Öffne im Bereich für Anhänge den gespeicherten privaten Screenshot, um die Quelle zu prüfen.
review-retry = Zuletzt gespeicherte Werte prüfen
review-updating = Die Referenzwerte werden erneut geprüft. Erst danach kannst du Werte bestätigen.
review-summary_prefix = Prüfung:
review-approval_scope = Du bestätigst den angezeigten Wert mit der aktuellen Abweichungsstufe. Wenn du den Wert änderst, erlischt die Bestätigung.
review-policy_uex = Preisprüfung mit gespeicherten UEX-Parametern
review-policy_fallback = Preisprüfung mit geprüftem Ersatzwert aus der Dokumentation
review-average_band = Für den Durchschnittspreis einer Ware gilt die doppelte Toleranz.
review-elapsed =
    { $unit ->
        [day] { $count ->
            [one] { $count } Tag
           *[other] { $count } Tage
        }
        [hour] { $count ->
            [one] { $count } Stunde
           *[other] { $count } Stunden
        }
        [minute] { $count ->
            [one] { $count } Minute
           *[other] { $count } Minuten
        }
       *[second] { $count ->
            [one] { $count } Sekunde
           *[other] { $count } Sekunden
        }
    }
review-group_title = Screenshot-Prüfung
review-group_scope = Diese Hinweise lassen den Entwurf unverändert. Prüfe vor dem Bearbeiten die Originalaufnahmen.
review-group_full = Der Scrollbereich ist lückenlos erfasst und die benötigten Abschnitte sind geöffnet.
review-group_sections = Die Abdeckung ist unklar. Prüfe die Überschriften, die geöffneten Abschnitte und die Seitenübergänge.
review-group_unknown = Die Scrollposition ist unklar. Nimm auf jeder Seite die Bildlaufleiste mit auf.
review-group_before = Lücke vor Seite { $number }
review-group_after = Lücke nach Seite { $number }
review-group_between = Lücke zwischen Seite { $first } und { $second }
review-group_clipped = Ein Name ist abgeschnitten. Nimm zum Prüfen die ganze Karte auf.
review-group_unbounded = Ein Name ist unklar. Tallyline kann nicht feststellen, welche Waren fehlen.
review-group_unavailable = Für dieses Terminal ist kein aktueller Vergleich verfügbar.
review-group_empty = UEX führt für diese Handelsrichtung am Terminal keine Waren auf.
review-group_partial = Nur teilweise sichtbar · { $name }
review-group_unobserved = Nicht beobachtet · { $name }
review-group_opposite = Auf der Gegenseite gelistet · { $name }
review-group_unexpected = An diesem Terminal nicht gelistet · { $name }
review-group_unverified = Handelsrichtung prüfen · { $name }
review-group_entered = Nicht beobachtet, bereits im Entwurf · { $name }
review-group_incomplete = Erfassung möglicherweise unvollständig
review-group_repeated = Mehrere Karten auf einer Seite · { $name }
review-group_ambiguous = Prüfe die Schreibweise eines unklaren Warennamens.
review-worksheet_help = Wähle Preis und Bestand getrennt. Wenn du die Bilder, das Terminal oder die Warenauswahl änderst, gehen ungespeicherte Änderungen verloren. Beim Speichern bleiben Werte und maskierte Bildausschnitte auf diesem Gerät. An UEX wird nichts gesendet.
review-choice_price = Die Preise unterscheiden sich. Vergleiche vor der Auswahl die Originalkarten.
review-choice_stock = Die Bestände unterscheiden sich. Vergleiche vor der Auswahl die Originalkarten.
review-choice_use = Auswählen
review-choice_clear = Auswahl aufheben
review-choice_action = { $action } · { $image } · { $name } · { $field }
review-choice_zero = Wähle einen Preis größer als null.
review-working_price = Preis im Vergleich · { $name }
review-working_stock = Bestand im Vergleich · { $name }
review-card_position = Seite { $page } · Karte { $card } · { $name }
review-card_price = Preis · { $value } aUEC/SCU
review-card_stock = Bestand · { $value } SCU
review-card_status = Status · { $value }
review-card_status_issue = Status · { $reason }
review-status_save_failed = Die Statusbestätigung für Ware { $commodity } konnte nicht gespeichert werden. Prüfe den aktuellen Vergleich.
review-saving_status = Statusbestätigung wird gespeichert…
review-card_price_issue = Preis · { $reason }
review-card_stock_issue = Bestand · { $reason }
review-card_heading = Unbestätigte Lesungen
review-card_unknown = Unbekannte Ware
review-card_uncertain = Namen prüfen
review-card_missing = Keine Lesung
review-card_multiple = Mehrere Lesungen
review-card_unreadable = Nicht lesbar
review-card_digits = Ziffern prüfen
review-card_precision = Nachkommastellen prüfen
review-card_currency = Währungssymbol prüfen
