<?php

declare(strict_types=1);

function ini_get_memory_limit(): string
{
    return ini_get('memory_limit');
}

function ini_get_any(string $option): string
{
    return ini_get($option);
}
