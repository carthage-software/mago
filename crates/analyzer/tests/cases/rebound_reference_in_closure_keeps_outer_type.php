<?php

declare(strict_types=1);

final class ReboundReferenceBox
{
}

function rebound_reference_in_closure(): int
{
    $text = 'abc';
    $rebind = function () use (&$text): void {
        $box = new ReboundReferenceBox();
        $text = &$box;
    };
    $rebind();

    return strlen($text);
}
