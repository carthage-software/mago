<?php

declare(strict_types=1);

/**
 * PHP adds `bits` and `channels` only when the format gives them: a PNG has no `channels`, a TIFF has neither.
 */
function channels_or_default(string $data): int
{
    $info = getimagesizefromstring($data);
    if ($info === false) {
        return 0;
    }

    return $info['channels'] ?? 3;
}

function has_bits(string $file): bool
{
    $info = getimagesize($file);

    return $info !== false && isset($info['bits']);
}

function channels_unchecked(string $file): void
{
    $info = getimagesize($file);
    if ($info === false) {
        return;
    }

    /** @mago-expect analysis:possibly-undefined-string-array-index */
    echo $info['channels'];
}

function bits_unchecked(string $data): void
{
    $info = getimagesizefromstring($data);
    if ($info === false) {
        return;
    }

    /** @mago-expect analysis:possibly-undefined-string-array-index */
    echo $info['bits'];
}
