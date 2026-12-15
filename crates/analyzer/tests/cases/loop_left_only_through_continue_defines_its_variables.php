<?php

declare(strict_types=1);

/** @return never */
function stop_continue_only(): never { exit(1); }

function forReturn_continue_only(): int {
    for ($i = 0; $i < 3; $i++) {
        if (mt_rand(0, 1) === 1) { $z = 1; continue; }
        return 2;
    }
    return $z;
}
/** @throws Exception */
function doThrow_continue_only(): int {
    do {
        if (mt_rand(0, 1) === 1) { $z = 1; continue; }
        throw new Exception();
    } while (mt_rand(0, 1) === 1);
    return $z;
}
function whileReturn_continue_only(): int {
    $i = 0;
    while ($i < 3) { $i++; if (mt_rand(0, 1) === 1) { $z = 1; continue; } return 2; }
    return $z;
}
/** @throws Exception */
function foreachThrow_continue_only(): int {
    foreach ([1, 2] as $_) { if (mt_rand(0, 1) === 1) { $z = 1; continue; } throw new Exception(); }
    return $z;
}
function neverCall_continue_only(): int {
    foreach ([1, 2] as $_) { if (mt_rand(0, 1) === 1) { $z = 1; continue; } stop_continue_only(); }
    return $z;
}
/** @param list<int> $l */
function notEntered_continue_only(array $l): int {
    foreach ($l as $_) { if (mt_rand(0, 1) === 1) { $z = 1; continue; } return 2; }
    // @mago-expect analysis:possibly-undefined-variable
    return $z;
}
function notEveryContinue_continue_only(): int {
    for ($i = 0; $i < 3; $i++) {
        if (mt_rand(0, 1) === 1) { $z = 1; continue; }
        if (mt_rand(0, 1) === 1) { continue; }
        return 2;
    }
    // @mago-expect analysis:possibly-undefined-variable
    return $z;
}
