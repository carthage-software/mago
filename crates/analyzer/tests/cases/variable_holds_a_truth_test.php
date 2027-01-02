<?php

declare(strict_types=1);

final class Song
{
    public function title(): string
    {
        return 'title';
    }
}

function negated(?Song $song): string
{
    $missing = !$song;

    return $missing ? '' : $song->title();
}

function cast(?Song $song): string
{
    $present = (bool) $song;
    if ($present) {
        return $song->title();
    }

    return '';
}

function checked(?Song $song, ?Song $other): string
{
    $present = isset($song);
    $missing = empty($other);

    return ($present ? $song->title() : '') . ($missing ? '' : $other->title());
}

function changed_since(?Song $song, ?Song $other): string
{
    $present = (bool) $song;
    $song = $other;
    if ($present) {
        // @mago-expect analysis:possible-method-access-on-null
        return $song->title();
    }

    return '';
}
