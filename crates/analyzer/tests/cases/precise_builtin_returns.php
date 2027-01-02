<?php

declare(strict_types=1);

/** @return non-falsy-string */
function real_path(string $path): string
{
    $real = realpath($path);

    return $real === false ? '/' : $real;
}

function get_hook(ReflectionProperty $property): ?ReflectionMethod
{
    return $property->getHooks()['get'] ?? null;
}
