import { docs, website } from "./site";

export const languageSiteName = "Blyx Programming Language";
export const handbookSiteName = "Blyx Documentation";

export function pageMetadata(
    title: string,
    description: string,
    canonical: string,
    image = { url: website + "/blyx.png", alt: "The Blyx penguin" },
) {
    const siteName = new URL(canonical).origin === docs ? handbookSiteName : languageSiteName;
    return {
        title,
        description,
        authors: [{ name: "Rahul Chaube", url: "https://www.rahulchaube1.com/" }],
        creator: "Rahul Chaube",
        publisher: "Rahul Chaube",
        robots: { index: true, follow: true },
        alternates: { canonical },
        openGraph: {
            type: "website" as const,
            siteName,
            title,
            description,
            url: canonical,
            images: [image],
        },
        twitter: {
            card: "summary_large_image" as const,
            title,
            description,
            images: [image.url],
        },
    };
}
