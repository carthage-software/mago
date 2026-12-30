<?php

declare(strict_types=1);

/**
 * @throws RuntimeException
 */
function ternary_leaving_branch_keeps_condition(?string $a, ?string $b): int
{
    $a !== null || $b !== null ? 1 : throw new RuntimeException();

    return $a === null ? strlen($b) : 1;
}
