import { findChapter, formats, levels, roles } from "./chapters";

export type Application = {
    group: string;
    name: string;
    email: string;
    role: string;
    level: string;
    format: string;
    note: string;
    consent: true;
};

export function validate(input: unknown): Application | string {
    if (!input || typeof input !== "object" || Array.isArray(input)) return "Check your application.";
    const record = input as Record<string, unknown>;
    const field = (name: string) => typeof record[name] === "string" ? record[name].trim() : "";
    if (field("homepage")) return "Please leave the website field empty.";
    const group = findChapter(record.group);
    if (!group) return "Choose a listed Blyx Developer Group.";
    const name = field("name"), email = field("email"), note = field("note");
    if (!name || name.length > 64 || /[<>\p{Cc}\p{Cf}]|https?:|www\./iu.test(name))
        return "Use your name or nickname, up to 64 characters.";
    const [local, domain] = email.split("@");
    if (!domain || local.length > 64 || email.length > 254 || email.includes("..") ||
        !/^[a-z0-9_+%'-]+(?:\.[a-z0-9_+%'-]+)*@[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)+$/i.test(email))
        return "Enter an email address where the organizer can reach you.";
    const role = roles.find(x => x === record.role), level = levels.find(x => x === record.level);
    const format = formats.find(x => x === record.format);
    if (!role || !level || !format || (group.slug === "online" && format !== "Online"))
        return "Choose your experience, role and preferred meeting format.";
    if (note.length > 400 || /[<>\p{Cf}]|https?:|www\./iu.test(note) || /\p{Cc}/u.test(note.replace(/[\r\n]/g, "")))
        return "Use up to 400 characters without links or markup.";
    if (record.consent !== true) return "Please agree to receive email about your group.";
    return { group: group.slug, name, email, role, level, format, note, consent: true };
}
