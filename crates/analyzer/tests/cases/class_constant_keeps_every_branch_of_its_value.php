<?php

declare(strict_types=1);

final class ClassConstantPlatform
{
    public const SEPARATOR = PHP_INT_SIZE === 8 ? 'wide' : 'narrow';

    public const FLAGS = PHP_INT_SIZE === 8 ? [1, 2] : null;
}

function class_constant_union(): string
{
    if (ClassConstantPlatform::SEPARATOR === 'narrow') {
        return 'narrow';
    }

    return 'wide';
}

function class_constant_union_with_null(): int
{
    if (ClassConstantPlatform::FLAGS === null) {
        return 0;
    }

    return ClassConstantPlatform::FLAGS[0];
}
