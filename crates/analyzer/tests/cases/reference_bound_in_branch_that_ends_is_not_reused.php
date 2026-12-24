<?php

declare(strict_types=1);

function boundInIf_reference_branch(bool $b, int $v): int {
    if ($b) { $r = &$v; return $r; }
    $r = 2;
    return $r;
}
/** @throws Exception */
function boundInElseif_reference_branch(bool $b, int $v): int {
    if ($b) { echo 1; } elseif ($v > 1) { $r = &$v; $r++; throw new Exception(); }
    $r = 2;
    return $r;
}
function boundInElse_reference_branch(bool $b, int $v): int {
    if ($b) { echo 1; } else { $r = &$v; $r++; return $r; }
    $r = 2;
    return $r;
}
function onlyInIf_reference_branch(bool $b, int $v): int {
    if ($b) { $r = &$v; }
    // @mago-expect analysis:reference-reused-from-confusing-scope
    $r = 2;
    return $v;
}
function inTry_reference_branch(bool $b, int $v): int {
    try {
        if ($b) { $r = &$v; return $r; }
    } finally {
        // @mago-expect analysis:reference-reused-from-confusing-scope
        $r = 2;
        echo $r, $v;
    }
    return 0;
}
/** @param list<int> $list */
function loopContinue_reference_branch(array $list, int $v): void {
    foreach ($list as $i) {
        if ($i) { $r = &$v; continue; }
        // @mago-expect analysis:reference-reused-from-confusing-scope
        $r = 2;
    }
}
