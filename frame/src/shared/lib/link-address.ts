// Only unambiguous host names override a scheme with a numeric payload.
const HOST_PORT = /^(?:localhost|[\w-]+(?:\.[\w-]+)+):\d+(?:[/?#]|$)/iu;
const SCHEME = /^[a-z][a-z0-9+.-]*:/iu;

/** A bare loopback host names this computer, whose servers speak HTTP. */
function loopback(text: string) {
  const authority = text.split(/[/?#]/u)[0] ?? "";
  if (authority.includes("@")) return false;
  const bracketed = /^\[([^\]]+)\]/u.exec(authority)?.[1];
  if (bracketed !== undefined) return bracketed === "::1";
  const host = (authority.split(":")[0] ?? "").replace(/\.+$/u, "").toLowerCase();
  if (host === "localhost" || host.endsWith(".localhost")) return true;
  const octets = host.split(".");
  return (
    octets.length === 4 &&
    octets[0] === "127" &&
    octets.every((octet) => /^\d{1,3}$/u.test(octet) && Number(octet) <= 255)
  );
}

/** Keep the spelling for Markdown and the parsed URL for browser navigation. */
export function parseLinkAddress(raw: string) {
  const text = raw.trim();
  if (!text) return null;
  const bare = !(SCHEME.test(text) && !HOST_PORT.test(text));
  const href = bare ? `${loopback(text) ? "http" : "https"}://${text}` : text;
  try {
    const url = new URL(href);
    // Chromium can accept a space in the host and encode it as %20.
    return url.hostname.includes("%20") ? null : { href, url };
  } catch {
    return null;
  }
}
