<?php

declare(strict_types=1);

final class DocblockPragmaHolder
{
    /**
     * @mago-ignore analysis:non-existent-class-like
     * @var list<DocblockPragmaMissingItem>
     */
    public ?DocblockPragmaMissingSignature $item = null;
}

/**
 * @mago-ignore analysis:non-existent-class-like
 * @param list<DocblockPragmaMissingParameter> $items
 */
function docblock_pragma_covers_its_docblock(array $items): int
{
    return count($items);
}
