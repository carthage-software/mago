<?php

declare(strict_types=1);

interface Readable {}

interface Writable {}

interface Seekable {}

/** @param list<Readable&Writable> $streams */
function narrower_haystack(Readable $stream, array $streams): void
{
    if (in_array($stream, $streams, true)) {
        // @mago-expect analysis:type-confirmation
        Mago\confirm($stream, 'Readable&Writable');
    }
}

/** @param list<Readable> $streams */
function wider_haystack(Readable&Writable $stream, array $streams): void
{
    if (in_array($stream, $streams, true)) {
        // @mago-expect analysis:type-confirmation
        Mago\confirm($stream, 'Readable&Writable');
    }
}

/** @param list<Writable> $streams */
function unrelated_haystack(Readable&Seekable $stream, array $streams): void
{
    if (in_array($stream, $streams, true)) {
        // @mago-expect analysis:type-confirmation
        Mago\confirm($stream, 'Writable&Readable&Seekable');
    }
}
