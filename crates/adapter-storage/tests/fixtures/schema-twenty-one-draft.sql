-- SPDX-FileCopyrightText: 2026 Lucas Greuloch
-- SPDX-License-Identifier: GPL-3.0-or-later

PRAGMA user_version=21;
INSERT INTO reports(id, version, kind, payload, ocr_sha256) VALUES (
    1, 0, 'ocr',
    '{"group":{"terminal":11,"channel":"live","side":"buy","environment":"live","window_ms":600000,"pages":[{"capture":[42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42],"captured_ms":1000,"digest":[0,225,109,109,113,64,42,113,129,240,114,138,17,200,248,226,230,19,106,127,226,252,208,130,149,61,115,187,51,6,118,80]}]},"created_ms":1100,"rows":[{"commodity":42,"sources":[{"capture":[42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42,42],"card":2}],"price":{"typed":"4293"},"stock":{"typed":"0"}}],"findings":{"scroll":"unknown","full_coverage":false,"names":{"clipped":false,"unbounded":false,"ambiguous":false},"partial_only":[],"repeated_cards":[],"catalogue":"no_reference"}}',
    X'05449002992F9FED370179D4B7213FE0C2D40D4F4046CA50364A80145E555E25'
);
INSERT INTO report_recents(report_id, changed_order) VALUES (1, 1);
INSERT INTO ocr_pages(report_id, ordinal, capture_sha256, pair_sha256, source_payload) VALUES (
    1, 0,
    X'2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A2A',
    X'3333333333333333333333333333333333333333333333333333333333333333',
    '{"image":{"captured_ms":1000,"source":"file_name","uncertain":false,"assignment":{"bound":{"channel":"live","environment":"live","source":"path"}}},"version":{"certain":"4.9"},"dimensions":[720,320],"shop":[[160,10],[710,10],[710,310],[160,310]],"location":[[10,50],[135,50],[135,75],[10,75]],"header_bottom":9,"cards":[{"side":"buy","name":{"unique":42},"choice":"pending","name_boxes":[[[4622945017495814144,4626604192193052672],[4632515166703976448,4626604192193052672],[4632515166703976448,4629841154425225216],[4622945017495814144,4629841154425225216]]],"sizes":[1,2,4,8,16,24,32],"size_box":[[4641592734702895104,4635611391447793664],[4643000109586448384,4635611391447793664],[4643000109586448384,4636455816377925632],[4641592734702895104,4636455816377925632]],"numbers":{"card_index":2,"price":"missing","quantity":"missing"},"price_heights":[],"stock_heights":[]}]}'
);
