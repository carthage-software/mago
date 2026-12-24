<?php

declare(strict_types=1);

function platform_word_size(): string
{
    return match (PHP_INT_SIZE) {
        4 => '32-bit',
        8 => '64-bit',
    };
}
