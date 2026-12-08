<?php

declare(strict_types=1);

namespace App;

use function Other\helper as strlen;
use function Safe\json_encode;

function encode(): void
{
    // @mago-expect analysis:non-existent-function,mixed-argument
    echo json_encode([1]);
}

function length(): void
{
    // @mago-expect analysis:non-existent-function,mixed-argument
    echo strlen('abc');
}

function encoder(): void
{
    // @mago-expect analysis:non-existent-function
    $encode = json_encode(...);
}

function qualified(): void
{
    // @mago-expect analysis:non-existent-function
    $count = Sub\count(...);
}

function global_fallback(): int
{
    return \count([1]) + count([2]);
}
