<?php

declare(strict_types=1);

final class ForeachTargetId {}

final class ForeachTargetPhoto {}

function foreach_target_takes_id(ForeachTargetId $id): void {}

/** @param list<ForeachTargetId> $ids */
function foreach_target_existing_variable(array $ids, ForeachTargetId $id): void
{
    foreach ($ids as $id) {
        foreach_target_takes_id($id);
        $id = new ForeachTargetPhoto();
    }
}

/** @param non-empty-list<array{photo: ForeachTargetId}> $links */
function foreach_target_from_earlier_loop(array $links): void
{
    foreach ($links as $link) {
    }

    foreach ($links as $link) {
        foreach_target_takes_id($link['photo']);
        $link['photo'] = new ForeachTargetPhoto();
    }
}

/** @param list<ForeachTargetId> $ids */
function foreach_target_outer_variable_still_changes(array $ids, ForeachTargetId $outer): void
{
    foreach ($ids as $id) {
        foreach_target_takes_id($outer);
        $outer = new ForeachTargetPhoto();
    }
}
