<?php

declare(strict_types=1);

function unknown_instance_property(mixed $post): void
{
    // @mago-expect analysis:non-existent-class-like
    if (!$post instanceof \UnknownWordPressPost) {
        return;
    }

    // @mago-expect analysis:non-existent-class-like
    if ('publish' !== $post->post_status) {
        return;
    }

    echo 'reached';
}
