-- SPDX-FileCopyrightText: 2026 Lucas Greuloch
-- SPDX-License-Identifier: GPL-3.0-or-later

PRAGMA user_version=23;
UPDATE reports
SET version = 1,
    payload = substr(payload, 1, length(payload) - 1) ||
        ',"review":{"revision":1,"earlier":{"time_ms":900,"version":{"certain":"4.9"}},"age":null,"major_prices":[]}}',
    ocr_sha256 = X'34FBDF58716576AC7DA19A983E226C005CDF0642EEFA17BB16F7DE8C6ED142E7'
WHERE id = 1;
UPDATE report_recents SET changed_order = 2 WHERE report_id = 1;
