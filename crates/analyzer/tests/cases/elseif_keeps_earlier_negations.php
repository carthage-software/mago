<?php

declare(strict_types=1);

function elseif_keeps_earlier_negations(?string $a, bool $b, ?string $c): int
{
    if ($a === null && $b) {
        return 1;
    }

    if ($c === null) {
        return 2;
    } elseif (!$b) {
        return 3;
    } elseif (strlen($a) > 1) {
        return 4;
    }

    return 0;
}
