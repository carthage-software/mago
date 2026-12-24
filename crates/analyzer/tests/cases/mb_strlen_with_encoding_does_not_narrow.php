<?php

declare(strict_types=1);

function mb_strlen_with_encoding_does_not_narrow(string $value): string
{
    if (mb_strlen($value, 'ISO-2022-JP')) {
        return $value;
    }

    if ($value === '') {
        return 'empty';
    }

    return 'escape sequences only';
}
