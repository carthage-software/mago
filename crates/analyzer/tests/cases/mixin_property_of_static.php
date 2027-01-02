<?php

declare(strict_types=1);

/** @template T */
final class MixedInBox
{
    /** @var list<T> */
    public array $values = [];

    /** @param T $value */
    public function __construct(
        public mixed $value,
    ) {}
}

/** @mixin MixedInBox<static> */
class BoxedModel
{
    public function __get(string $name): mixed
    {
        return $name;
    }
}

final class BoxedSong extends BoxedModel {}

function read_mixed_in_properties(BoxedModel $model, BoxedSong $song): void
{
    \Mago\confirm($model->value, 'BoxedModel');
    \Mago\confirm($song->value, 'BoxedSong');
    \Mago\confirm($song->values, 'list<BoxedSong>');
}
