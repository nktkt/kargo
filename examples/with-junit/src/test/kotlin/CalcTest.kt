import org.junit.jupiter.api.Test
import kotlin.test.assertEquals

class CalcTest {
    @Test
    fun `add two positive numbers`() {
        assertEquals(5, Calc().add(2, 3))
    }

    @Test
    fun `add negative and positive number`() {
        assertEquals(0, Calc().add(-1, 1))
    }
}
