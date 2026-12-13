review-stock_tolerance = Gültige Toleranz
review-and = und
review-scu = SCU
review-stock = Bestand · Ware
review-confirm_stock = Bestand bestätigen für Ware
review-policy_scu = Vorläufige Richtwerte aus öffentlichen Beispieldaten: 20 % und 16 SCU. Beide Grenzen kannst du unabhängig voneinander nur senken.
review-title = Preise, Bestände und Status prüfen
review-pending = Die Prüfung wartet auf die zuletzt gespeicherten Werte und Referenzdaten.
review-major_count = stark abweichend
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
