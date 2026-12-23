<?php

declare(strict_types=1);

final class ForeachRebindingPost
{
    public int $id = 0;
}

/**
 * @return non-empty-array<int, ForeachRebindingPost|int>
 */
function foreach_rebinding_posts(): array
{
    return [1];
}

function foreach_rebinding_use(int $first, int $second): void
{
    echo $first + $second;
}

function foreach_rebinding_forgets_value_properties(): void
{
    $posts = foreach_rebinding_posts();

    foreach ($posts as $post) {
        // @mago-expect analysis:invalid-property-access,possibly-null-argument
        foreach_rebinding_use(1, $post->id);
    }

    $count = 0;
    foreach ($posts as $post) {
        $count++;
        // @mago-expect analysis:invalid-property-access,possibly-null-argument
        foreach_rebinding_use($count, $post->id);
    }
}
