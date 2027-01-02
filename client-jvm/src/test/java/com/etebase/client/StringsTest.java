package com.etebase.client;

import com.etebase.client.internal.NativeLoader;

import org.junit.BeforeClass;
import org.junit.Test;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNull;

/**
 * Strings that go into the library and come back out. They cross JNI in both directions, so
 * they show whether text survives the conversion on this JVM.
 */
public class StringsTest {
    @BeforeClass
    public static void loadNative() {
        NativeLoader.load();
    }

    private static String roundTrip(String value) {
        ItemMetadata meta = new ItemMetadata();
        meta.setName(value);
        return meta.getName();
    }

    @Test
    public void textWithoutEmojiIsUnchanged() {
        assertEquals("Café, Ünïcode, 漢字, Ελληνικά", roundTrip("Café, Ünïcode, 漢字, Ελληνικά"));
    }

    @Test
    public void emoji() {
        assertEquals("\uD83C\uDF74Menu", roundTrip("\uD83C\uDF74Menu"));
        // a ZWJ sequence: man, woman, girl
        String zwj = "\uD83D\uDC68\u200D\uD83D\uDC69\u200D\uD83D\uDC67";
        assertEquals(zwj, roundTrip(zwj));
    }

    @Test
    public void everyStringOfTheMetadata() {
        ItemMetadata meta = new ItemMetadata();
        meta.setItemType("type \uD83D\uDCDD");
        meta.setName("name \uD83C\uDF74");
        meta.setDescription("description \uD83D\uDE00 café");
        meta.setColor("#ff0000 \uD83D\uDFE5");
        assertEquals("type \uD83D\uDCDD", meta.getItemType());
        assertEquals("name \uD83C\uDF74", meta.getName());
        assertEquals("description \uD83D\uDE00 café", meta.getDescription());
        assertEquals("#ff0000 \uD83D\uDFE5", meta.getColor());
    }

    @Test
    public void nulInsideAString() {
        assertEquals("a\u0000b", roundTrip("a\u0000b"));
    }

    @Test
    public void aLoneSurrogateBecomesTheReplacementCharacter() {
        // not valid text, so it cannot reach Rust as it is
        assertEquals("a\uFFFDb", roundTrip("a\uD83Cb"));
    }

    @Test
    public void emptyAndNull() {
        assertEquals("", roundTrip(""));
        assertNull(roundTrip(null));
    }
}
