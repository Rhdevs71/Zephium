// Implements nano-setTimeout-booster (alias nano-stb) from uBlock Origin's wiki, Resources Library: "nano-setTimeout-booster.js".
function basunandaSetTimeoutBooster(needle, delay, ratio) {
    basunandaBoostTimer('setTimeout', needle, delay, ratio);
}
