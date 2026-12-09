<?php

declare(strict_types=1);

function finally_continues_from_normal_completion_value(): int
{
    return rand(1, 10);
}

function finally_continues_from_normal_completion(): int
{
    try {
        $value = finally_continues_from_normal_completion_value();
    } finally {
        $copy = $value ?? null;
    }

    return $copy;
}
