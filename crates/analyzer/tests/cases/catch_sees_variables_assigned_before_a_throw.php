<?php

declare(strict_types=1);

function catch_after_assigned_throw(string $s): string
{
    try {
        if ($s === '') {
            $reason = 'empty';
            throw new InvalidArgumentException();
        }

        return $s;
    } catch (InvalidArgumentException) {
        return $reason;
    }
}
