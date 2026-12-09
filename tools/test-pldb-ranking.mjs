import assert from "node:assert/strict";
import test from "node:test";
import { parseBlyxRank } from "../website/src/lib/pldb.mjs";

const entry = (cells, name = "blyx") =>
    '<h1><a href="/concepts/' + name + '.html">' + (name === "blyx" ? "Blyx" : "PHP") + '</a></h1><table><tr>' + cells + '</tr></table>';

test("reads the current labelled rank, including formatted future rankings", () => {
    assert.equal(parseBlyxRank(entry('<td>0<span>Years Old</span></td><td>#2203<span>on PLDB</span></td>')), 2203);
    assert.equal(parseBlyxRank(entry('<td class="rank"> #1,234 <span>on PLDB</span></td>')), 1234);
    assert.equal(parseBlyxRank(entry('<td>#9<span>on PLDB</span></td>')), 9);
});

test("rejects another language, unlabelled numbers and malformed results", () => {
    const good = '<td>#10<span>on PLDB</span></td>';
    assert.equal(parseBlyxRank(entry(good, "php")), null);
    for (const cell of ['#2203 on PLDB', '<td>#7<span>Years Old</span></td>',
        '<td>#0<span>on PLDB</span></td>', '<td>#1,23<span>on PLDB</span></td>',
        '<td>#99999999999999999999<span>on PLDB</span></td>']) {
        assert.equal(parseBlyxRank(entry(cell)), null);
    }
});
