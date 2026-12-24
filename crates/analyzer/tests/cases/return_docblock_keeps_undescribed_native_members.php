<?php

declare(strict_types=1);

class ReturnDocblockKeepsNativeOutput
{
}

final class ReturnDocblockKeepsNativeFinalOutput
{
}

/**
 * @return iterable<object>
 */
function return_docblock_keeps_native_class(bool $one): iterable|ReturnDocblockKeepsNativeOutput
{
    if ($one) {
        return new ReturnDocblockKeepsNativeOutput();
    }

    return [new ReturnDocblockKeepsNativeOutput()];
}

/**
 * @return iterable<object>
 */
function return_docblock_keeps_native_final_class(bool $one): iterable|ReturnDocblockKeepsNativeFinalOutput
{
    if ($one) {
        return new ReturnDocblockKeepsNativeFinalOutput();
    }

    return [new ReturnDocblockKeepsNativeFinalOutput()];
}

/**
 * @return iterable<object>
 */
function return_docblock_describes_overlapping_members(): array|Traversable
{
    return [];
}
