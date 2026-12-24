// Linux builds do not compile yet, so stop before Cargo with a clear note.
if (process.platform === "linux") {
  console.error(
    "Basunanda isn't available on Linux yet. We're working on it; follow https://github.com/Rhdevs71/Basunanda for news.",
  );
  process.exit(1);
}
