-- SPDX-FileCopyrightText: 2026 Lucas Greuloch
-- SPDX-License-Identifier: GPL-3.0-or-later

PRAGMA user_version=22;
UPDATE reports
SET version = 1,
    payload = substr(payload, 1, length(payload) - 1) ||
        ',"review":{"revision":1,"earlier":null,"age":null,"major_prices":[{"commodity":42,"amount":"4293"}]}}',
    ocr_sha256 = X'3A8C4B437474F7ADB6301DD697464986D830D9CC34FDCB833657C9392E906D88'
WHERE id = 1;
UPDATE report_recents SET changed_order = 2 WHERE report_id = 1;
