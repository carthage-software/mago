<?php

declare(strict_types=1);

/** @type HookTemplateId = int */
final class HookTemplateSource {}

/**
 * @template T of object
 *
 * @type HookTemplateRow = array{id: int}
 * @import-type HookTemplateId from HookTemplateSource
 */
final class HookTemplateCell
{
    /** @var list<T> */
    public array $items = [] {
        /** @return list<T> */
        get {
            /** @var mixed $loaded */
            $loaded = $this->items;
            /** @var list<T> $items */
            $items = $loaded;

            return $items;
        }
        /** @param list<T> $value */
        set(array $value) {
            $this->items = $value;
        }
    }

    public int $first {
        get {
            /** @var mixed $loaded */
            $loaded = ['id' => 1];
            /** @var HookTemplateRow $row */
            $row = $loaded;

            return $row['id'];
        }
    }

    public int $second {
        get {
            /** @var mixed $loaded */
            $loaded = 2;
            /** @var HookTemplateId $id */
            $id = $loaded;

            return $id;
        }
    }

    /** @param T $promoted */
    public function __construct(
        public object $promoted {
            get {
                /** @var mixed $loaded */
                $loaded = $this->promoted;
                /** @var T $object */
                $object = $loaded;

                return $object;
            }
        },
    ) {}
}

/** @param HookTemplateCell<HookTemplateSource> $cell */
function hook_template_read(HookTemplateCell $cell): HookTemplateSource
{
    $cell->items = [$cell->promoted];
    $cell->items = [new stdClass()]; // @mago-expect analysis:invalid-property-assignment-value

    return $cell->items[0] ?? $cell->promoted;
}
