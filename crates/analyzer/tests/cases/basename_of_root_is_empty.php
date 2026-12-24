<?php

declare(strict_types=1);

function is_root(string $directory): bool
{
    return basename(rtrim($directory, '/') . '/') === '';
}

/** @param non-empty-string $path */
function has_no_name(string $path): bool
{
    return basename($path) === '';
}
