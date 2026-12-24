<?php

declare(strict_types=1);

function try_condition_fail(): never
{
    exit(1);
}

function try_condition_holds_when_every_catch_never_returns(?string $value): int
{
    try {
        $ok = $value !== null;
        echo random_int(0, 1);
    } catch (Exception) {
        try_condition_fail();
    }

    return $ok ? strlen($value) : 0;
}
