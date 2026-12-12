<?php

declare(strict_types=1);

namespace Mago\Tests\Sdk\Unit\Syntax;

use Mago\Sdk\Exception\InvalidArgumentException;
use Mago\Sdk\Internal\Syntax\NodeStore;
use Mago\Sdk\Internal\Syntax\ResolvedNameStore;
use Mago\Sdk\Internal\Syntax\TriviaStore;
use Mago\Sdk\PHPVersion;
use Mago\Sdk\Syntax\AttributeExpression;
use Mago\Sdk\Syntax\NodeKind;
use Mago\Sdk\Syntax\SourceFile;
use PHPUnit\Framework\TestCase;

use function pack;

final class AttributeExpressionTest extends TestCase
{
    private const NO_NODE = 4_294_967_295;

    public function testNonAttributeNodeIsRejected(): void
    {
        $source = self::source(
            'foo()',
            [NodeKind::FunctionCall],
            pack('CNNNNN', 0, 0, 5, self::NO_NODE, self::NO_NODE, self::NO_NODE),
            1,
        );

        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage('An attribute view requires an attribute node.');

        AttributeExpression::fromNode($source, $source->getNode(0));
    }

    public function testAttributeWithoutParenthesesHasNoArguments(): void
    {
        $records =
            pack('CNNNNN', 0, 0, 3, self::NO_NODE, 1, self::NO_NODE)
            . pack('CNNNNN', 1, 0, 3, 0, self::NO_NODE, self::NO_NODE);
        $source = self::source('Foo', [NodeKind::Attribute, NodeKind::Identifier], $records, 2);

        $attribute = AttributeExpression::fromNode($source, $source->getNode(0));

        self::assertSame('Foo', $source->getText($attribute->name));
        self::assertSame([], $attribute->arguments);
        self::assertNull($attribute->getArgument(0, 'name'));
    }

    /**
     * @param list<NodeKind> $kinds
     * @param int<0, 4294967295> $count
     */
    private static function source(string $contents, array $kinds, string $records, int $count): SourceFile
    {
        return new SourceFile(
            PHPVersion::fromParts(8, 3),
            'fixture.php',
            $contents,
            [0],
            new NodeStore($kinds, $records, $count),
            new ResolvedNameStore('', '', '', 0),
            new TriviaStore('', 0),
            null,
        );
    }
}
