<?php

declare(strict_types=1);

function switch_true_keeps_negated_cases(?string $a, ?string $b): int
{
    switch (true) {
        case $a === null && $b === null:
            return 0;
    }

    return $a === null ? strlen($b) : strlen($a);
}
