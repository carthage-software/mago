<?php

declare(strict_types=1);

function is_word(string $text): bool
{
    if (preg_match('/^\w+$/', $text) === 1) {
        return true;
    }

    return preg_match_all('/\w/', $text) === strlen($text);
}
