<?php

declare(strict_types=1);

function always_true_offset_take(string $s): void {}

/** @param array{test: string|null} $a */
function always_true_offset_maybe(array $a): void
{
    if ($a['test'] === null) {
        $a['test'] = '';
    }

    always_true_offset_take($a['test']);
}

/** @param array{test: null} $a */
function always_true_offset_write(array $a): void
{
    if ($a['test'] === null) {
        $a['test'] = '';
    }

    always_true_offset_take($a['test']);
}
